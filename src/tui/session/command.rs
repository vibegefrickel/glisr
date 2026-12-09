//! The command line of `:` in every tab. The loop owns the run: it hands the keys to the line of
//! the current tab and runs a command through the tab, so each tab gives only its actions.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseEventKind};

use crate::tui::{
    command::{self, Command, CommandLine, Step},
    frame::{self, ParsedCommand},
    session::Session,
    tabs::Tab,
};

/// The text of `:delete` when the remove key finds nothing to remove.
pub(crate) const NOTHING_SELECTED: &str = "nothing selected to delete";

/// What the command line needs of the session of a tab.
pub(crate) trait CommandTab {
    /// The open command line of the tab.
    fn command_line(&mut self) -> Option<&mut CommandLine>;
    /// `:` opens the line, only in the normal mode. The result is `false` while a prompt, a
    /// picker, a form, a question or the help takes the keys.
    fn open_command_line(&mut self) -> bool;
    /// Closes the line, and the tab gets its normal mode back. A waiting question or waiting
    /// results stay back until `after_command`.
    fn close_command_line(&mut self);
    /// The end of each close and each command in the tab, as at the end of a key: a waiting
    /// question or waiting results can open now.
    fn after_command(&mut self) {}
    /// `:help`: the box with the commands of the tab.
    fn show_commands(&mut self);
    /// `:delete`: the remove key on the selection. With `ask`, the question of the key waits for
    /// its `y`, else the session answers it.
    fn delete(&mut self, ask: bool);
    /// `:reload`: the fetch key. Only a tab with a fetch key lists the command.
    fn reload(&mut self) {}
    /// A command that only some tabs list, as `:merge` or `:rename new name`. `args` is the
    /// trimmed text after the name.
    fn tab_command(&mut self, _command: Command, _args: &str) {}
    /// An error of the line, in red in the message row.
    fn command_error(&mut self, text: String);
}

/// The methods of `CommandTab` that every tab shares, for a session whose `app` holds the line
/// in `overlay` as `Overlay::Command`, the help as `Overlay::Commands`, and `keys` and `status`.
/// `Overlay` is the enum of the tab at the call site. `$tab` names the commands of the line.
macro_rules! shared_methods {
    ($tab:expr) => {
        fn command_line(&mut self) -> Option<&mut $crate::tui::command::CommandLine> {
            match &mut self.app.overlay {
                Some(Overlay::Command(line)) => Some(line),
                _ => None,
            }
        }

        fn open_command_line(&mut self) -> bool {
            if self.app.overlay.is_some() {
                return false;
            }
            self.app.keys.reset();
            self.app.status.clear();
            self.app.overlay = Some(Overlay::Command($crate::tui::command::CommandLine::new(
                $tab,
            )));
            true
        }

        fn close_command_line(&mut self) {
            self.app.overlay = None;
        }

        fn show_commands(&mut self) {
            self.app.overlay = Some(Overlay::Commands);
        }

        fn command_error(&mut self, text: String) {
            self.app.status.error = Some(text);
        }
    };
}
pub(crate) use shared_methods;

/// The answer `y` to the question of a remove key, for `:delete!`.
pub(crate) fn yes() -> KeyEvent {
    KeyEvent::from(KeyCode::Char('y'))
}

impl Session {
    /// The session of `tab`, for the command line.
    fn command_tab(&mut self, tab: Tab) -> &mut dyn CommandTab {
        match tab {
            Tab::Weather => &mut self.weather,
            Tab::Routes => &mut self.routes,
            Tab::Transport => &mut self.transport,
            Tab::Gear => &mut self.gear,
        }
    }

    /// The open command line takes every key, and `:` opens it. A click closes the line and goes
    /// on to the tab. The wheel and a pointer move keep the line and its text. `None` hands the
    /// event on. `Some(true)` quits.
    pub(super) fn command_event(&mut self, event: &Event) -> Option<bool> {
        let current = self.bar.current;
        let tab = self.command_tab(current);
        let Some(line) = tab.command_line() else {
            let Event::Key(key) = event else {
                return None;
            };
            return (command::opens(key) && tab.open_command_line()).then_some(false);
        };
        let key = match event {
            Event::Key(key) => key,
            Event::Mouse(mouse) if matches!(mouse.kind, MouseEventKind::Down(_)) => {
                tab.close_command_line();
                tab.after_command();
                return None;
            }
            _ => return Some(false),
        };
        // `Ctrl-c` quits in every mode, on the command line too.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(true);
        }
        match line.key(key) {
            Step::Stay => Some(false),
            Step::Close => {
                tab.close_command_line();
                tab.after_command();
                Some(false)
            }
            // The command runs before a waiting question or waiting results open, so `y` of
            // `:delete!` answers only the question of the remove key.
            Step::Run(text) => {
                tab.close_command_line();
                let quit = self.run_command(&text);
                if !quit && self.bar.current == current {
                    self.command_tab(current).after_command();
                }
                Some(quit)
            }
        }
    }

    /// Runs the typed line. A tab command changes the tab as a click on the tab does. The result
    /// is `true` for `:quit`.
    fn run_command(&mut self, text: &str) -> bool {
        let tab = self.bar.current;
        let parsed = match frame::parse_command(command::of(tab), text) {
            Ok(Some(parsed)) => parsed,
            Ok(None) => return false,
            Err(error) => {
                self.command_tab(tab).command_error(error.to_string());
                return false;
            }
        };
        let ParsedCommand {
            command,
            bang,
            args,
        } = parsed;
        match command {
            Command::Quit => return true,
            Command::Help => self.command_tab(tab).show_commands(),
            Command::Delete => self.command_tab(tab).delete(!bang),
            Command::Reload => self.command_tab(tab).reload(),
            Command::Import
            | Command::Kind
            | Command::Merge
            | Command::Split
            | Command::Group
            | Command::Rename
            | Command::Sheet
            | Command::Template => self.command_tab(tab).tab_command(command, args),
            Command::Weather => self.change_tab(Tab::Weather),
            Command::Routes => self.change_tab(Tab::Routes),
            Command::Transport => self.change_tab(Tab::Transport),
            Command::Gear => self.change_tab(Tab::Gear),
        }
        false
    }
}
