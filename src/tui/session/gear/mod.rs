//! The session of the Gear tab: the app state, the key map and the store. An edit goes through
//! the store, and the app then gets the new library before the next draw.

mod edit;
mod editor;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    io,
    process::{self, Stdio},
};

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use tuilibr::text_field::editor::{Edited, edit_text};

use crate::{
    config::Config,
    model::Library,
    store::Store,
    tui::{
        gear::{
            app::{App, Command, is_web_url},
            keys::KeyMap,
        },
        links::Navigate,
        session::mouse_acts,
    },
};

/// The app state plus what the tab needs for the store, the browser and the editor.
#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) app: App,
    keys: KeyMap,
    store: Store,
    /// Opens the URL of a link. The tests put a function here that opens no browser.
    open_url: fn(&str) -> io::Result<()>,
    /// Ctrl-G in a text field asks for the editor. The loop opens it after the key.
    editor_pending: bool,
    /// Edits a text in the editor of the user. The tests put a function here that starts no
    /// editor.
    pub(super) edit_text: fn(&str, bool) -> Edited,
    /// `gr` asks the loop for the Routes tab. The loop takes it after the key.
    navigation: Option<Navigate>,
}

impl Session {
    /// The app starts with the library of the store and the layout of the config.
    pub(crate) fn new(config: &Config, library: Library, store: Store) -> Self {
        Self {
            app: App::new(library, config.layout),
            keys: KeyMap::default(),
            store,
            open_url: open_in_browser,
            editor_pending: false,
            edit_text: |text, multi_line| edit_text(text, multi_line),
            navigation: None,
        }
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
    pub(crate) fn left_tab(&mut self) {
        self.keys.reset();
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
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
        if editor::opens_editor(key) && self.app.editor_text().is_some() {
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
        let Some(action) = self.keys.action(*key) else {
            return false;
        };
        let command = self.app.apply(action);
        self.run(command)
    }

    /// Runs the command of the app. An edit goes to the store, and the app then gets the new
    /// library before the next draw. The result is `true` when the user quits.
    fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => true,
            Some(Command::Edit(change)) => {
                let result = edit::run(&self.store, &change)
                    .and_then(|target| Ok((self.store.load()?, target)));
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

    /// Opens the web URL of a link. A failure shows in the message row.
    fn open(&mut self, url: &str) {
        let result = if is_web_url(url) {
            (self.open_url)(url)
        } else {
            Err(io::Error::other(
                "only a URL with https:// or http:// opens",
            ))
        };
        match result {
            Ok(()) => format!("opened {url}").clone_into(&mut self.app.status.text),
            Err(error) => {
                tracing::warn!("open {url} failed: {error}");
                self.app.status.error = Some(format!("cannot open {url}: {error}"));
            }
        }
    }
}

/// Opens `url` with the macOS command `open`, so the default browser shows it. The TUI owns the
/// terminal, so `open` gets no standard streams.
fn open_in_browser(url: &str) -> io::Result<()> {
    let status = process::Command::new("open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("open ended with {status}")))
    }
}
