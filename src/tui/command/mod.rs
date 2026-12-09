//! The command line of `:`, as in schnattr: one table of commands per tab for the parse with `!`
//! and the arguments, the completion of Tab and `:help`, with the helpers of `tuilibr`. It is pure.
//! The session runs a parsed command through the action of its key, so a key and its command
//! never differ.

pub(crate) mod help;
#[cfg(test)]
mod tests;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::text::Span;
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::tui::{
    frame::{self, CommandSpec, OmniboxView},
    tabs::Tab,
};

/// What the command line can run. Each command uses the key of the tab that does the same, or
/// the action of the tab that has no key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    /// `x` on the selection of the tab.
    Delete,
    /// A click on the Gear tab.
    Gear,
    /// The solo trip or the group trip of the Routes tab. It has no key.
    Group,
    Help,
    /// The import of a GPX file of the Routes tab. It has no key.
    Import,
    /// The kind of the only track of an adventure of the Routes tab: planned or tracked. It has
    /// no key.
    Kind,
    /// The merge of two adventures of the Routes tab, or of two items of the Gear tab.
    Merge,
    /// `q`.
    Quit,
    /// `r`: the fetch of the tab.
    Reload,
    /// `R` of the Routes tab, or the new name at once.
    Rename,
    /// A click on the Routes tab.
    Routes,
    /// The A4 sheet of the tab: an adventure, a list, a forecast or the trips. It has no key.
    Sheet,
    /// The split of an adventure of the Routes tab. It has no key.
    Split,
    /// The template mark of a list of the Gear tab. It has no key.
    Template,
    /// A click on the Transport tab.
    Transport,
    /// A click on the Weather tab.
    Weather,
}

/// A command without a question and without arguments.
const fn plain(name: &'static str, about: &'static str, command: Command) -> Spec {
    CommandSpec {
        name,
        about,
        asks: false,
        takes_args: false,
        command,
    }
}

/// One row of a table. Each `about` fits the box of `:help` on 80 columns.
type Spec = CommandSpec<'static, Command>;

const DELETE: Spec = CommandSpec {
    name: "delete",
    about: "remove the selection, as x does",
    asks: true,
    takes_args: false,
    command: Command::Delete,
};
const GEAR: Spec = plain("gear", "go to the Gear tab", Command::Gear);
const HELP: Spec = plain("help", "show this list", Command::Help);
const QUIT: Spec = plain("quit", "quit glisr, as q does", Command::Quit);
const RELOAD: Spec = plain("reload", "fetch again, as r does", Command::Reload);
const ROUTES_TAB: Spec = plain("routes", "go to the Routes tab", Command::Routes);
const TRANSPORT_TAB: Spec = plain("transport", "go to the Transport tab", Command::Transport);
const WEATHER_TAB: Spec = plain("weather", "go to the Weather tab", Command::Weather);

/// The commands of the Routes tab, in the order of Tab and `:help`.
const ROUTES: [Spec; 15] = [
    DELETE,
    GEAR,
    plain("group", "toggle a solo or a group trip", Command::Group),
    HELP,
    plain(
        "import",
        "import a GPX file into the adventure",
        Command::Import,
    ),
    plain(
        "kind",
        "make the only track tracked or planned",
        Command::Kind,
    ),
    plain("merge", "merge the adventure into another", Command::Merge),
    QUIT,
    RELOAD,
    CommandSpec {
        name: "rename",
        about: "rename the adventure: :rename new name",
        asks: false,
        takes_args: true,
        command: Command::Rename,
    },
    ROUTES_TAB,
    plain(
        "sheet",
        "write the A4 sheet of the adventure",
        Command::Sheet,
    ),
    plain("split", "move a track out", Command::Split),
    TRANSPORT_TAB,
    WEATHER_TAB,
];

/// The commands of the Weather tab, with the fetch key `r` and the sheet of the forecast.
const WEATHER: [Spec; 9] = [
    DELETE,
    GEAR,
    HELP,
    QUIT,
    RELOAD,
    ROUTES_TAB,
    plain(
        "sheet",
        "write the A4 sheet of the forecast",
        Command::Sheet,
    ),
    TRANSPORT_TAB,
    WEATHER_TAB,
];

/// The commands of the Gear tab: the merge of two items, the sheet and the template mark of a
/// list.
const GEAR_COMMANDS: [Spec; 10] = [
    DELETE,
    GEAR,
    HELP,
    plain("merge", "merge the item into another item", Command::Merge),
    QUIT,
    ROUTES_TAB,
    plain("sheet", "write the A4 sheet of the list", Command::Sheet),
    plain(
        "template",
        "mark the list as a template or a trip",
        Command::Template,
    ),
    TRANSPORT_TAB,
    WEATHER_TAB,
];

/// The commands of the Transport tab, with the sheet of the right pane.
const TRANSPORT: [Spec; 8] = [
    DELETE,
    GEAR,
    HELP,
    QUIT,
    ROUTES_TAB,
    plain("sheet", "write the A4 sheet of the trips", Command::Sheet),
    TRANSPORT_TAB,
    WEATHER_TAB,
];

/// The commands of `tab`.
pub(crate) const fn of(tab: Tab) -> &'static [Spec] {
    match tab {
        Tab::Routes => &ROUTES,
        Tab::Weather => &WEATHER,
        Tab::Gear => &GEAR_COMMANDS,
        Tab::Transport => &TRANSPORT,
    }
}

/// The open command line of a tab: the text after the `:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandLine {
    pub(crate) field: TextField,
    /// The tab that gives the commands.
    tab: Tab,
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
    /// An empty line with the commands of `tab`.
    pub(crate) fn new(tab: Tab) -> Self {
        Self {
            field: TextField::default(),
            tab,
        }
    }

    /// Text edits the line, Tab completes it, Enter runs it and Esc closes it.
    pub(crate) fn key(&mut self, key: &KeyEvent) -> Step {
        if key.kind == KeyEventKind::Release {
            return Step::Stay;
        }
        match key.code {
            KeyCode::Esc => return Step::Close,
            KeyCode::Enter => return Step::Run(self.field.text().to_owned()),
            KeyCode::Backspace if self.field.text().is_empty() => return Step::Close,
            KeyCode::Tab if key.modifiers.is_empty() => {
                let (text, _) = frame::complete_command(of(self.tab), self.field.text());
                self.field = TextField::from(text.as_str());
            }
            _ => {
                if let Some(edit) = line_edit_for_key(key) {
                    self.field.edit_text(edit);
                }
            }
        }
        Step::Stay
    }

    /// The names that start with the typed text, while the user types. An empty line names
    /// none.
    pub(crate) fn candidates(&self) -> Vec<&'static str> {
        let text = self.field.text();
        if text.is_empty() {
            return Vec::new();
        }
        frame::command_candidates(of(self.tab), text)
    }

    /// The line in the message row: a `:` before the text, and the matching names at the right
    /// edge.
    pub(crate) fn view(&self) -> OmniboxView<'_> {
        let names = self.candidates();
        OmniboxView::Typed {
            prompt: Span::raw(":"),
            field: &self.field,
            right: (!names.is_empty()).then(|| Span::raw(names.join("  "))),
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
