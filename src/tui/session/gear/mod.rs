//! The session of the Gear tab: the app state, the key map and the store. An edit goes through
//! the store, and the app then gets the new library before the next draw.

mod edit;
mod editor;
#[cfg(test)]
pub(crate) mod tests;

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use tuilibr::text_field::{
    Edit as TextEdit, edit_for_key,
    editor::{Edited, edit_text},
};

use crate::{
    config::Config,
    model::Library,
    sheet,
    store::Store,
    tui::{
        command::{self as line, CommandLine},
        gear::{
            app::{App, Command, Edit, Overlay, Target},
            keys::Action,
        },
        links::Navigate,
        session::{
            command::{CommandTab, NOTHING_SELECTED, yes},
            editor::open_url,
            mouse_acts,
        },
        tabs::Tab,
        web::{self, OpenUrl},
    },
};

/// The text of `:merge` when the cursor is on no item.
const NO_ITEM: &str = "no item selected to merge";
/// The text of `:template` when the cursor is on no list.
const NO_LIST: &str = "no list selected to change";

/// The app state plus what the tab needs for the store, the browser and the editor.
#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) app: App,
    store: Store,
    /// Opens the URL of a link. The tests put a function here that opens no browser.
    open_url: OpenUrl,
    /// Ctrl-G in a text field asks for the editor. The loop opens it after the key.
    editor_pending: bool,
    /// Edits a text in the editor of the user. The tests put a function here that starts no
    /// editor.
    pub(super) edit_text: fn(&str, bool) -> Edited,
    /// `gr` asks the loop for the Routes tab. The loop takes it after the key.
    navigation: Option<Navigate>,
    /// The directory of the sheets of `:sheet`.
    sheets_dir: PathBuf,
    /// Opens a written sheet in the browser. A test opens nothing.
    pub(super) open_sheet: fn(&Path) -> std::io::Result<()>,
}

impl Session {
    /// The app starts with the library of the store and the layout of the config. The sheets go
    /// into `sheets_dir`.
    pub(crate) fn new(
        config: &Config,
        library: Library,
        store: Store,
        sheets_dir: PathBuf,
    ) -> Self {
        Self {
            app: App::new(library, config.layout),
            store,
            open_url: web::open_in_browser,
            editor_pending: false,
            edit_text: |text, multi_line| edit_text(text, multi_line),
            navigation: None,
            sheets_dir,
            open_sheet: sheet::open,
        }
    }

    /// `:sheet`: writes the sheet of the list in the right pane and opens it in the browser.
    fn write_sheet(&mut self) {
        let Some(list) = self.app.selected_list() else {
            self.app.status.error =
                Some("No list is open: :sheet writes the sheet of a list.".to_owned());
            return;
        };
        let written = sheet::write_packing(list, &self.app.library, &self.sheets_dir)
            .map_err(|error| format!("{error:#}"));
        let status = &mut self.app.status;
        crate::tui::session::editor::open_sheet(
            self.open_sheet,
            written,
            (&mut status.text, &mut status.error),
        );
    }

    /// `true` while a text input, a dialog or the help takes the keys, so `H` and `L` stay in
    /// the tab.
    pub(crate) const fn takes_letters(&self) -> bool {
        self.app.filtering() || self.app.in_dialog() || self.app.waits_for_a_key()
    }

    /// `true` once after Ctrl-G in a text field, so the loop lends the terminal to the editor.
    pub(crate) const fn take_editor_pending(&mut self) -> bool {
        std::mem::replace(&mut self.editor_pending, false)
    }

    /// The request of the last key for another tab, one time.
    pub(crate) const fn take_navigation(&mut self) -> Option<Navigate> {
        self.navigation.take()
    }

    /// The tab goes away: a pending first key of a pair drops.
    pub(crate) const fn left_tab(&mut self) {
        self.app.keys.reset();
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
        // A click or the wheel drops the first key of a pair.
        if let Event::Mouse(mouse) = event
            && mouse_acts(mouse.kind)
        {
            self.app.keys.reset();
        }
        let key = match event {
            Event::Key(key) => key,
            // A pointer move carries no action and keeps the text on the screen.
            Event::Mouse(mouse) if mouse_acts(mouse.kind) => {
                let command = self.app.mouse(*mouse);
                return self.run(command);
            }
            _ => return false,
        };
        if key.kind == KeyEventKind::Release {
            return false;
        }
        // `Ctrl-c` quits in every mode, in the filter input too.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        self.app.status.clear();
        // Ctrl-G in a text field opens the editor after this key.
        if edit_for_key(key) == Some(TextEdit::OpenEditor) && self.app.editor_text().is_some() {
            self.editor_pending = true;
            return false;
        }
        // The filter input takes the letters, so `q` and `j` go into the text.
        if self.app.filtering() {
            self.app.filter_key(*key);
            return false;
        }
        // A dialog takes the plain key, so its letters never reach the key map.
        if self.app.in_dialog() {
            let command = self.app.dialog_key(*key);
            return self.run(command);
        }
        // The help takes the next key, also a key that the key map does not know.
        if self.app.waits_for_a_key() {
            self.app.overlay = None;
            return false;
        }
        let Some(action) = self.app.keys.action(*key) else {
            return false;
        };
        let command = self.app.apply(action);
        self.run(command)
    }

    /// Runs the command of the app. An edit goes to the store, and the app then gets the new
    /// library before the next draw. The result is `true` when the user quits.
    pub(super) fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => true,
            Some(Command::Edit(change)) => {
                let written = edit::run(&self.store, &change);
                // SQLite gives the id of the newest removed list to the next new list, so the
                // links of the removed list go at once, not at the next tab change.
                if written.is_ok()
                    && let Edit::RemoveList(id) = &change
                {
                    self.app
                        .adventures
                        .retain(|adventure| adventure.list != *id);
                }
                // The edit is in the store, so a failed load is no failed edit.
                let result = written.and_then(|target| {
                    let library = self.store.load();
                    Ok((
                        library.context("Saved, but the list does not load")?,
                        target,
                    ))
                });
                self.app.edited(result);
                false
            }
            Some(Command::Open(url)) => {
                self.open(&url);
                false
            }
            Some(Command::OpenAdventure(id)) => {
                self.navigation = Some(Navigate::Routes(id));
                false
            }
            None => false,
        }
    }

    /// Loads the library again after another tab wrote a list, for example the copy of the
    /// Packing list box of the Routes tab. The cursor keeps its place.
    pub(crate) fn load_library(&mut self) {
        let result = self.store.load().map(|library| (library, Target::Stay));
        self.app.edited(result);
    }

    /// Opens the web URL of a link. A failure shows in the message row.
    fn open(&mut self, url: &str) {
        let status = &mut self.app.status;
        open_url(self.open_url, url, &mut status.text, &mut status.error);
    }

    /// Runs the action of a command. When the action does nothing, `nothing` shows in the
    /// message row and the result is `false`.
    fn command_action(&mut self, action: Action, nothing: &str) -> bool {
        self.app.status.clear();
        let command = self.app.apply(action);
        let silent = self.app.status.text.is_empty() && self.app.status.error.is_none();
        if command.is_none() && self.app.overlay.is_none() && silent {
            nothing.clone_into(&mut self.app.status.text);
            return false;
        }
        self.run(command);
        true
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
        self.app.overlay = Some(Overlay::Command(CommandLine::new(Tab::Gear)));
        true
    }

    fn close_command_line(&mut self) {
        self.app.overlay = None;
    }

    fn show_commands(&mut self) {
        self.app.overlay = Some(Overlay::Commands);
    }

    /// `x` of the view: a row and an empty category go at once, the others ask first.
    fn delete(&mut self, ask: bool) {
        if self.command_action(Action::Remove, NOTHING_SELECTED) && !ask && self.app.in_dialog() {
            let command = self.app.dialog_key(yes());
            self.run(command);
        }
    }

    /// `:merge` and `:template` run the action that has no key.
    fn tab_command(&mut self, command: line::Command, _args: &str) {
        let (action, nothing) = match command {
            line::Command::Merge => (Action::Merge, NO_ITEM),
            line::Command::Template => (Action::Template, NO_LIST),
            line::Command::Sheet => {
                self.write_sheet();
                return;
            }
            _ => return,
        };
        self.command_action(action, nothing);
    }

    fn command_error(&mut self, text: String) {
        self.app.status.error = Some(text);
    }
}
