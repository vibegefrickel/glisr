//! Ctrl-G in a text field opens the editor of the user, as in schnattr and Claude Code. The app
//! gives the text of the field with the focus. The session lends the terminal to the editor and
//! gives the result back here. Every text field of glisr takes part: the `/` filter, a prompt,
//! the draft of a description, the filter of a picker and the text fields of the item form.

use tuilibr::text_field::TextField;

use crate::tui::gear::app::{App, FormField, ItemForm, Overlay, Pane};

impl App {
    /// The text of the field with the focus, and `true` for the draft of a description, the one
    /// field with line breaks. `None` when no text field has the focus.
    pub(crate) fn editor_text(&self) -> Option<(String, bool)> {
        let (field, multi_line) = match self.overlay.as_ref()? {
            Overlay::Filter => (self.filter(), false),
            Overlay::Prompt(prompt) => (&prompt.field, prompt.kind.multi_line()),
            Overlay::Picker(picker) => (&picker.filter, false),
            Overlay::Form(form) => (form_field(form)?, false),
            Overlay::Help | Overlay::Question(_) | Overlay::Command(_) | Overlay::Commands => {
                return None;
            }
        };
        Some((field.text().to_owned(), multi_line))
    }

    /// Puts the text of the editor into the field with the focus, as if the user typed it: a new
    /// filter moves the cursor to the first match, and the weight keeps its digits only.
    pub(crate) fn take_editor_text(&mut self, text: String) {
        match self.overlay.as_mut() {
            Some(Overlay::Filter) => {
                let field = match self.pane {
                    Pane::Lists => &mut self.entry_filter,
                    Pane::Content => &mut self.content_filter,
                };
                if field.set_text(text) {
                    self.filter_changed();
                }
            }
            Some(Overlay::Prompt(prompt)) => {
                prompt.field.set_text(text);
            }
            Some(Overlay::Picker(picker)) => {
                picker.filter.set_text(text);
                picker.cursor = 0;
            }
            Some(Overlay::Form(form)) => take_form_text(form, text),
            Some(
                Overlay::Help | Overlay::Question(_) | Overlay::Command(_) | Overlay::Commands,
            )
            | None => {}
        }
    }
}

/// The text field of the form with the focus: the filter of its picker while the picker is
/// open, else the name, the description or the weight.
const fn form_field(form: &ItemForm) -> Option<&TextField> {
    if let Some(picker) = &form.picker {
        return Some(&picker.filter);
    }
    match form.field {
        FormField::Name => Some(&form.name),
        FormField::Description => Some(&form.description),
        FormField::Weight => Some(&form.weight),
        FormField::ClosetCategory => None,
    }
}

/// `take_editor_text` for the form.
fn take_form_text(form: &mut ItemForm, text: String) {
    if let Some(picker) = &mut form.picker {
        picker.filter.set_text(text);
        picker.cursor = 0;
        return;
    }
    let field = form.field;
    let text = if field == FormField::Weight {
        text.chars().filter(char::is_ascii_digit).collect()
    } else {
        text
    };
    if let Some(focused) = form.focused_field() {
        focused.set_text(text);
    }
}
