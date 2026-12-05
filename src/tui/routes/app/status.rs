//! The text of the message row, the mode of the status bar and the overlay that takes the keys
//! before the panes.

use crossterm::event::KeyEvent;

use crate::{
    model::AdventureId,
    tui::{
        command::CommandLine,
        routes::app::{App, ListPicker, MergeAsk, Pane, PlacePicker, Prompt, Question},
        sources,
    },
};

/// A text or an error shows in the message row until the next key.
#[derive(Debug, Default)]
pub(crate) struct Status {
    pub(crate) text: String,
    pub(crate) error: Option<String>,
}

impl Status {
    /// The next key or click clears the text and the error.
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.error = None;
    }
}

/// The mode of the status bar, as in vim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Normal,
    Filter,
    Merge,
    Pick,
    /// The help screen or the box of `:help` is open.
    Help,
    /// The user types into a prompt or the draft of the notes.
    Edit,
    /// A question waits for `y` or Esc.
    Confirm,
    /// The user types a command after `:`.
    Command,
    /// The user is inside a box of the details, after `i` or `e`.
    Box,
}

impl Mode {
    /// The name in the long block.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Filter => "FILTER",
            Self::Merge => "MERGE",
            Self::Pick => "PICK",
            Self::Help => "HELP",
            Self::Edit => "EDIT",
            Self::Confirm => "CONFIRM",
            Self::Command => "COMMAND",
            Self::Box => "BOX",
        }
    }
}

/// What takes the keys before the panes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Overlay {
    /// The user types the `/` filter, so the letters go into it.
    Filter,
    /// The help screen with the keys.
    Help,
    /// The second page of the help: the data sources.
    Sources,
    /// `:merge`: the user picks the adventure that takes the selected one (`from`).
    Merge(AdventureId),
    /// The question of the merge waits for `y`, `o` or Esc.
    MergeAsk(MergeAsk),
    /// The Packing list box: the picker of the packing list over the details.
    ListPicker(ListPicker),
    /// `ob`: the picker of the hits of the place search over the details.
    PlacePicker(PlacePicker),
    /// A prompt or the draft of the notes in the message row.
    Prompt(Prompt),
    /// A question before a removal waits for `y` or Esc.
    Question(Question),
    /// The command line of `:`.
    Command(CommandLine),
    /// The box of `:help`.
    Commands,
}

impl App {
    /// The mode of the status bar follows the overlay, and the box that the user is inside.
    pub(crate) const fn mode(&self) -> Mode {
        match self.overlay {
            None if self.in_box && matches!(self.pane, Pane::Details) => Mode::Box,
            None => Mode::Normal,
            Some(Overlay::Filter) => Mode::Filter,
            Some(Overlay::Merge(_) | Overlay::MergeAsk(_)) => Mode::Merge,
            Some(Overlay::ListPicker(_) | Overlay::PlacePicker(_)) => Mode::Pick,
            Some(Overlay::Help | Overlay::Sources | Overlay::Commands) => Mode::Help,
            Some(Overlay::Command(_)) => Mode::Command,
            Some(Overlay::Prompt(_)) => Mode::Edit,
            Some(Overlay::Question(_)) => Mode::Confirm,
        }
    }

    /// `true` while the user types the filter, so the session sends the letters there.
    pub(crate) fn filtering(&self) -> bool {
        self.overlay == Some(Overlay::Filter)
    }

    /// `true` while a picker takes the keys: the packing lists of the Packing list box or the
    /// places of `ob`.
    pub(crate) const fn picking(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::ListPicker(_) | Overlay::PlacePicker(_))
        )
    }

    /// `true` while the help or the box of `:help` waits. Then a click counts as a key, and the
    /// wheel does nothing.
    pub(crate) const fn waits_for_a_key(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::Help | Overlay::Sources | Overlay::Commands)
        )
    }

    /// The key on the help: `?` or Tab on the keys shows the data sources, any other key
    /// closes the help.
    pub(crate) fn help_key(&mut self, key: &KeyEvent) {
        let turns = self.overlay == Some(Overlay::Help) && sources::turns_page(key);
        self.overlay = turns.then_some(Overlay::Sources);
    }
}
