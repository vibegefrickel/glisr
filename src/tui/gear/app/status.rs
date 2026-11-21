//! The text of the message row and the mode of the status bar.

use crate::tui::gear::app::{dialog::Prompt, dialog::Question, form::ItemForm, picker::Picker};

/// A text or an error shows in the message row until the next key.
#[derive(Debug, Default)]
pub(crate) struct Status {
    pub(crate) text: String,
    pub(crate) error: Option<String>,
}

impl Status {
    /// The next key or click clears the text and the error, so the message row shows the hint
    /// again.
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.error = None;
    }
}

/// What the keys do now. The status bar shows the mode in its block, as vim does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Normal,
    /// The user types the `/` filter.
    Filter,
    /// The help screen is open.
    Help,
    /// The user types into a prompt or the item form.
    Edit,
    /// The picker takes the keys.
    Pick,
    /// A question waits for `y` or Esc.
    Confirm,
}

impl Mode {
    /// The name in the long block.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Filter => "FILTER",
            Self::Help => "HELP",
            Self::Edit => "EDIT",
            Self::Pick => "PICK",
            Self::Confirm => "CONFIRM",
        }
    }

    /// The letter in the short block.
    pub(crate) fn letter(self) -> char {
        self.name().chars().next().unwrap_or('?')
    }
}

/// What takes the keys before the panes. Only one overlay is open at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Overlay {
    /// The user types the `/` filter of the pane with the focus, so the letters go into it.
    Filter,
    /// The help screen.
    Help,
    /// A one-line prompt in the message row: a name or a description.
    Prompt(Prompt),
    /// The picker over the right pane.
    Picker(Picker),
    /// The item form in the middle of the screen. It can hold a picker of its own.
    Form(ItemForm),
    /// A question in the message row.
    Question(Question),
}

impl super::App {
    /// The mode of the status bar follows the overlay.
    pub(crate) const fn mode(&self) -> Mode {
        match &self.overlay {
            None => Mode::Normal,
            Some(Overlay::Filter) => Mode::Filter,
            Some(Overlay::Help) => Mode::Help,
            Some(Overlay::Prompt(_)) => Mode::Edit,
            Some(Overlay::Form(form)) if form.picker.is_none() => Mode::Edit,
            Some(Overlay::Picker(_) | Overlay::Form(_)) => Mode::Pick,
            Some(Overlay::Question(_)) => Mode::Confirm,
        }
    }

    /// `true` while the user types the filter, so the session sends the letters there.
    pub(crate) const fn filtering(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Filter))
    }

    /// `true` while the help waits. Then a click counts as a key, and the wheel does nothing.
    pub(crate) const fn waits_for_a_key(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Help))
    }

    /// `true` while a prompt, the picker, the form or a question takes the keys. The session
    /// then sends the plain key there, and the mouse does nothing.
    pub(crate) const fn in_dialog(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::Prompt(_) | Overlay::Picker(_) | Overlay::Form(_) | Overlay::Question(_))
        )
    }
}
