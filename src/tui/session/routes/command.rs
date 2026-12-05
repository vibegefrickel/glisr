//! The command line of the Routes tab: `:delete` runs `x`, `:reload` runs `r`, and `:import`
//! runs the import of a GPX file, which has no key. Each action
//! ends as a key does: the view follows the selection, and after the command a waiting import
//! question shows.

use crate::tui::{
    command::CommandLine,
    routes::{app::Overlay, keys::Action},
    session::{
        command::{CommandTab, NOTHING_SELECTED, yes},
        routes::Session,
    },
};

impl Session {
    /// `:import`: the import of a GPX file, the only way into it in the TUI.
    pub(crate) fn import(&mut self) {
        self.run_action(Action::Import);
    }

    /// Runs `action` as its key does, and ends as `on_event` does.
    fn run_action(&mut self, action: Action) -> bool {
        self.app.status.clear();
        let command = self.app.apply(action);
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
        self.keys.reset();
        self.app.status.clear();
        self.app.overlay = Some(Overlay::Command(CommandLine::default()));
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

    /// `x`: the view "both" removes the adventure, the view of one track that track, and the
    /// cursor on a link that link.
    fn delete(&mut self, ask: bool) {
        let acted = self.run_action(Action::Remove);
        let silent = self.app.status.text.is_empty() && self.app.status.error.is_none();
        if !acted && silent {
            NOTHING_SELECTED.clone_into(&mut self.app.status.text);
        } else if !ask && self.app.in_dialog() {
            let command = self.app.dialog_key(&yes());
            self.run(command);
            self.follow_selection();
        }
    }

    fn reload(&mut self) {
        self.run_action(Action::Fetch);
    }

    fn command_error(&mut self, text: String) {
        self.app.status.error = Some(text);
    }
}
