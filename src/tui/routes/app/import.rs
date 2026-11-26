//! `i`: the import of a GPX file into the selected adventure. The view picks the kind of the
//! track, and the view "both" asks for it. The prompt takes the path, and the session runs the
//! steps of `glisr route import`. A question of the import waits in the message row for `y` or
//! `n`.

use std::path::Path;

use crate::{
    model::{Adventure, AdventureId, TrackKind},
    tui::routes::app::{
        App, View,
        dialog::{PromptKind, QuestionKind},
    },
};

impl App {
    /// `i`: asks for the kind in the view "both", else opens the prompt of the path. While an
    /// import runs, a second `i` waits.
    pub(super) fn import_key(&mut self) {
        if let Some(file) = &self.importing {
            self.status.text = format!("The import of {file} runs. Wait until it ends.");
            return;
        }
        let Some(id) = self.selected().map(|adventure| adventure.id) else {
            "No adventure to import into. Press a to add one.".clone_into(&mut self.status.text);
            return;
        };
        match self.view {
            View::Both => self.ask(
                "import a GPX file as".to_owned(),
                QuestionKind::ImportKind(id),
            ),
            View::Planned => self.prompt(PromptKind::Import(id, TrackKind::Planned), ""),
            View::Tracked => self.prompt(PromptKind::Import(id, TrackKind::Tracked), ""),
        }
    }

    /// The session started the import of `file`. The bar shows it until the import ends.
    pub(crate) fn import_started(&mut self, file: &Path) {
        let name = file.file_name().unwrap_or(file.as_os_str());
        self.importing = Some(name.to_string_lossy().into_owned());
    }

    /// A question of the import waits for `y` or `n`.
    pub(crate) fn ask_import(&mut self, question: String) {
        self.ask(question, QuestionKind::Import);
    }

    /// The import ended and changed nothing: the error, or the text after a no.
    pub(crate) fn import_ended(&mut self, result: Result<String, String>) {
        self.importing = None;
        match result {
            Ok(text) => self.status.text = text,
            Err(error) => self.status.error = Some(error),
        }
    }

    /// The store saved the track into `id`, and `adventures` is the new state. The shapes and
    /// the map of `id` draw again, and the cursor stays on its adventure.
    pub(crate) fn imported(&mut self, adventures: Vec<Adventure>, id: AdventureId, text: String) {
        let previous = self.selected().map(|adventure| adventure.id);
        self.adventures = adventures;
        self.drop_shapes(id);
        self.map.shown = None;
        self.map.failed = None;
        self.refresh_order();
        if let Some(previous) = previous {
            self.show(previous);
        }
        self.importing = None;
        self.status.text = text;
    }
}
