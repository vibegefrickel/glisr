//! The command line of `:`, as in schnattr: the commands of each tab, the parse with `!` and the
//! completion of Tab. It is pure. The session runs a parsed command through the action of its key,
//! so a key and its command never differ.

pub(crate) mod help;
#[cfg(test)]
mod tests;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::text::Span;
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::tui::{frame::OmniboxView, tabs::Tab};

/// What the command line can run. Each command uses the key of the tab that does the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    /// `x` on the selection of the tab.
    Delete,
    /// A click on the Gear tab.
    Gear,
    Help,
    /// The import of a GPX file of the Routes tab. It has no key.
    Import,
    /// `q`.
    Quit,
    /// `r`: the fetch of the tab.
    Reload,
    /// A click on the Routes tab.
    Routes,
    /// A click on the Transport tab.
    Transport,
    /// A click on the Weather tab.
    Weather,
}

impl Command {
    /// The name after the `:`.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Delete => "delete",
            Self::Gear => "gear",
            Self::Help => "help",
            Self::Import => "import",
            Self::Quit => "quit",
            Self::Reload => "reload",
            Self::Routes => "routes",
            Self::Transport => "transport",
            Self::Weather => "weather",
        }
    }

    /// One line for `:help`. It fits the box on 80 columns.
    pub(crate) const fn about(self) -> &'static str {
        match self {
            Self::Delete => "remove the selection, as x does",
            Self::Gear => "go to the Gear tab",
            Self::Help => "show this list",
            Self::Import => "import a GPX file into the adventure",
            Self::Quit => "quit glisr, as q does",
            Self::Reload => "fetch again, as r does",
            Self::Routes => "go to the Routes tab",
            Self::Transport => "go to the Transport tab",
            Self::Weather => "go to the Weather tab",
        }
    }
}

/// The commands of a tab without a fetch key, in the order of Tab and `:help`.
const WITHOUT_RELOAD: &[Command] = &[
    Command::Delete,
    Command::Gear,
    Command::Help,
    Command::Quit,
    Command::Routes,
    Command::Transport,
    Command::Weather,
];

/// The commands of a tab with the fetch key `r`.
const WITH_RELOAD: &[Command] = &[
    Command::Delete,
    Command::Gear,
    Command::Help,
    Command::Quit,
    Command::Reload,
    Command::Routes,
    Command::Transport,
    Command::Weather,
];

/// The commands of the Routes tab: the fetch key `r` and the import of a GPX file.
const ROUTES: &[Command] = &[
    Command::Delete,
    Command::Gear,
    Command::Help,
    Command::Import,
    Command::Quit,
    Command::Reload,
    Command::Routes,
    Command::Transport,
    Command::Weather,
];

/// The commands of `tab`. Only the Weather tab and the Routes tab have a fetch key, and only
/// the Routes tab has `:import`.
pub(crate) const fn of(tab: Tab) -> &'static [Command] {
    match tab {
        Tab::Routes => ROUTES,
        Tab::Weather => WITH_RELOAD,
        Tab::Transport | Tab::Gear => WITHOUT_RELOAD,
    }
}

/// A typed line, understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub(crate) command: Command,
    /// `!` after the name: `:delete!` runs without its question.
    pub(crate) bang: bool,
}

/// Why a line does not run. The message row shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ParseError {
    Unknown(String),
    /// `!` after a command that asks nothing.
    NoBang(&'static str),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(text) => write!(f, "unknown command: {text}"),
            Self::NoBang(name) => write!(f, "no ! for :{name}"),
        }
    }
}

/// The line as typed: `Ok(None)` for a blank line, else the command of `commands` or the reason
/// why the line has none. Only `delete` takes the `!`, because only it asks.
pub(crate) fn parse(line: &str, commands: &[Command]) -> Result<Option<Parsed>, ParseError> {
    let text = line.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (name, bang) = text
        .strip_suffix('!')
        .map_or((text, false), |name| (name, true));
    let Some(&command) = commands.iter().find(|command| command.name() == name) else {
        return Err(ParseError::Unknown(text.to_owned()));
    };
    if bang && command != Command::Delete {
        return Err(ParseError::NoBang(command.name()));
    }
    Ok(Some(Parsed { command, bang }))
}

/// The names of `commands` that start with `prefix`, in their order.
pub(crate) fn candidates(prefix: &str, commands: &[Command]) -> Vec<&'static str> {
    commands
        .iter()
        .map(|command| command.name())
        .filter(|name| name.starts_with(prefix))
        .collect()
}

/// Tab on `text`: the text grows as far as the matching names agree. With more than one match,
/// the names come too. A text with a `!` or a space is past the name and stays.
pub(crate) fn complete(text: &str, commands: &[Command]) -> (String, Vec<&'static str>) {
    if text.contains(['!', ' ']) {
        return (text.to_owned(), Vec::new());
    }
    let names = candidates(text, commands);
    match names[..] {
        [] => (text.to_owned(), Vec::new()),
        [one] => (one.to_owned(), Vec::new()),
        _ => (shared_prefix(&names), names),
    }
}

/// The longest start that every name shares.
fn shared_prefix(names: &[&str]) -> String {
    let Some(first) = names.first() else {
        return String::new();
    };
    first
        .chars()
        .enumerate()
        .take_while(|&(index, character)| {
            names
                .iter()
                .all(|name| name.chars().nth(index) == Some(character))
        })
        .map(|(_, character)| character)
        .collect()
}

/// The open command line: the text after the `:` and the names of the last Tab.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CommandLine {
    pub(crate) field: TextField,
    /// The names that an ambiguous Tab found. They show until the next edit.
    pub(crate) candidates: Vec<&'static str>,
}

/// What a key on the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    /// The line stays open.
    Stay,
    /// Esc, or Backspace on an empty line, as in vim.
    Close,
    /// Enter: the session closes the line and runs the text.
    Run(String),
}

impl CommandLine {
    /// Text edits the line, Tab completes it from `commands`, Enter runs it and Esc closes it.
    /// Every change of the text drops the names of the last Tab.
    pub(crate) fn key(&mut self, key: &KeyEvent, commands: &[Command]) -> Step {
        if key.kind == KeyEventKind::Release {
            return Step::Stay;
        }
        match key.code {
            KeyCode::Esc => return Step::Close,
            KeyCode::Enter => return Step::Run(self.field.text().to_owned()),
            KeyCode::Backspace if self.field.text().is_empty() => return Step::Close,
            KeyCode::Tab if key.modifiers.is_empty() => self.complete(commands),
            _ => {
                if let Some(edit) = line_edit_for_key(key)
                    && self.field.edit_text(edit)
                {
                    self.candidates.clear();
                }
            }
        }
        Step::Stay
    }

    /// Completes the name. The cursor goes to the end.
    fn complete(&mut self, commands: &[Command]) {
        let (text, names) = complete(self.field.text(), commands);
        self.field = TextField::from(text.as_str());
        self.candidates = names;
    }

    /// The line in the message row: a `:` before the text, and the names of the last Tab at the
    /// right edge.
    pub(crate) fn view(&self) -> OmniboxView<'_> {
        OmniboxView::Typed {
            prompt: Span::raw(":"),
            field: &self.field,
            right: (!self.candidates.is_empty()).then(|| Span::raw(self.candidates.join("  "))),
            cursor: true,
        }
    }
}

/// `:` without Ctrl and Alt opens the command line.
pub(crate) fn opens(key: &KeyEvent) -> bool {
    key.kind != KeyEventKind::Release
        && key.code == KeyCode::Char(':')
        && !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}
