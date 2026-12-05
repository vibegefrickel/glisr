//! The text of the message row and the mode of the status bar.

use crossterm::event::KeyEvent;

use crate::tui::{command::CommandLine, sources};

/// A text or an error shows in the message row until the next key.
#[derive(Debug, Default)]
pub(crate) struct Status {
    pub(crate) text: String,
    pub(crate) error: Option<String>,
}

impl Status {
    /// The next key or click clears the text and the error, so the message row is empty again.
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
    /// The user types a city or coordinates for `a`, or picks one of the results.
    Add,
    /// The user types the new name of a place.
    Rename,
    /// The question of `x` waits for a `y`.
    Confirm,
    /// The help screen or the box of `:help` is open.
    Help,
    /// The user types a command after `:`.
    Command,
}

impl Mode {
    /// The name in the long block.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Filter => "FILTER",
            Self::Add => "ADD",
            Self::Rename => "RENAME",
            Self::Confirm => "CONFIRM",
            Self::Help => "HELP",
            Self::Command => "COMMAND",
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
    /// The user types the `/` filter, so the letters go into it.
    Filter,
    /// The user types a city or coordinates. After Enter, the results take the keys.
    Add,
    /// The user types the new name.
    Rename,
    /// The question of `x`.
    Confirm,
    /// The help screen with the keys.
    Help,
    /// The second page of the help: the data sources.
    Sources,
    /// The command line of `:`.
    Command(CommandLine),
    /// The box of `:help`.
    Commands,
}

impl super::App {
    /// The mode of the status bar follows the overlay.
    pub(crate) const fn mode(&self) -> Mode {
        match &self.overlay {
            None => Mode::Normal,
            Some(Overlay::Filter) => Mode::Filter,
            Some(Overlay::Add) => Mode::Add,
            Some(Overlay::Rename) => Mode::Rename,
            Some(Overlay::Confirm) => Mode::Confirm,
            Some(Overlay::Help | Overlay::Sources | Overlay::Commands) => Mode::Help,
            Some(Overlay::Command(_)) => Mode::Command,
        }
    }

    /// `true` while the user types the filter, so the session sends the letters there.
    pub(crate) fn filtering(&self) -> bool {
        self.overlay == Some(Overlay::Filter)
    }

    /// `true` while a dialog of the place edits takes the keys: the add, the rename or the
    /// question.
    pub(crate) const fn in_dialog(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::Add | Overlay::Rename | Overlay::Confirm)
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
