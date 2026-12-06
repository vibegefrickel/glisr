//! The command line of the Routes tab: `:delete` runs `x`, `:reload` runs `r` and `:rename` runs
//! `R` or renames at once. `:import`, `:merge`, `:split` and `:group` have no key. Each action
//! ends as a key does: the app follows the selection, and after the command a waiting import
//! question shows.

use crate::tui::{
    command::{Command, CommandLine},
    routes::{
        app::{App, Command as AppCommand, Overlay},
        keys::Action,
    },
    session::{
        command::{CommandTab, NOTHING_SELECTED, yes},
        routes::Session,
    },
    tabs::Tab,
};

impl Session {
    /// Runs `action` as its key does, and ends as `on_event` does.
    fn run_action(&mut self, action: Action) -> bool {
        self.run_app(|app| app.apply(action))
    }

    /// Runs the app entry of a command, and ends as `on_event` does. A command has no focus, so
    /// it does not go through the box keys of `App::apply`.
    fn run_app(&mut self, entry: impl FnOnce(&mut App) -> Option<AppCommand>) -> bool {
        self.app.status.clear();
        let command = entry(&mut self.app);
        let acted = command.is_some() || self.app.overlay.is_some();
        self.run(command);
        self.follow_selection();
        acted
    }
}

impl CommandTab for Session {
    fn command_line(&mut self) -> Option<&mut CommandLine> {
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
        self.app.overlay = Some(Overlay::Command(CommandLine::new(Tab::Routes)));
        true
    }

    fn close_command_line(&mut self) {
        self.app.overlay = None;
    }

    /// A waiting import question opens, as at the end of `on_event`.
    fn after_command(&mut self) {
        self.offer_question();
    }

    fn show_commands(&mut self) {
        self.app.overlay = Some(Overlay::Commands);
    }

    /// On the Links box, the link under the cursor. Else the question of `x`: the adventure or
    /// one of its tracks, in every box and in the list.
    fn delete(&mut self, ask: bool) {
        let acted = self.run_app(App::delete_command);
        let silent = self.app.status.text.is_empty() && self.app.status.error.is_none();
        if !acted && silent {
            NOTHING_SELECTED.clone_into(&mut self.app.status.text);
        } else if !ask && self.app.in_dialog() {
            let command = self.app.dialog_key(&yes());
            self.run(command);
            self.follow_selection();
        }
    }

    /// The fetch of the track on top, in every box and in the list. The key `r` works only
    /// in the boxes of the POIs and of the areas.
    fn reload(&mut self) {
        self.run_app(App::fetch_key);
    }

    fn tab_command(&mut self, command: Command, args: &str) {
        let action = match command {
            Command::Import => Action::Import,
            Command::Merge => Action::Merge,
            Command::Split => Action::Split,
            Command::Group => Action::ToggleGroup,
            Command::Rename => {
                self.run_app(|app| app.rename_command(args));
                return;
            }
            Command::Kind => {
                self.run_app(App::kind_command);
                return;
            }
            Command::Sheet => {
                self.write_sheet();
                return;
            }
            _ => return,
        };
        self.run_action(action);
    }

    fn command_error(&mut self, text: String) {
        self.app.status.error = Some(text);
    }
}
