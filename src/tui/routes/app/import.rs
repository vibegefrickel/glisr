//! `:import`: the import of a GPX file into the selected adventure. The view picks the kind of the
//! track, and the view "both" asks for it. The file picker or the prompt takes the path, and the
//! session runs the steps of `glisr route import`. A question of the import waits in the message row for `y` or
//! `n`.

use std::path::{Path, PathBuf};

use crate::{
    model::{Adventure, AdventureId, TrackKind},
    tui::routes::app::{
        App, Command, View,
        dialog::{PromptKind, QuestionKind},
    },
};

/// The pick of a GPX file that `:import` asks the loop for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FilePick {
    pub(crate) id: AdventureId,
    pub(crate) kind: TrackKind,
    /// The folder where the picker starts.
    pub(crate) dir: PathBuf,
}

impl App {
    /// `:import`: asks for the kind in the view "both", else asks for the file (`ask_file`). While an
    /// import runs, a second `:import` waits.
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
            View::Planned => self.ask_file(id, TrackKind::Planned),
            View::Tracked => self.ask_file(id, TrackKind::Tracked),
        }
    }

    /// Asks the loop for the file picker. Without a picker, the prompt of the path opens. The
    /// picker starts in the folder of the last import, else in the home directory.
    pub(super) fn ask_file(&mut self, id: AdventureId, kind: TrackKind) {
        if !self.file_picker {
            self.prompt(PromptKind::Import(id, kind), "");
            return;
        }
        let dir = self.import_dir.as_ref().or(self.home.as_ref());
        self.file_pick = Some(FilePick {
            id,
            kind,
            dir: dir.cloned().unwrap_or_else(|| PathBuf::from(".")),
        });
    }

    /// The picker ended. One file starts the import. No file or several files import nothing.
    /// A failed picker shows its error and opens the prompt of the path.
    pub(crate) fn picked(
        &mut self,
        id: AdventureId,
        kind: TrackKind,
        picked: Result<Vec<PathBuf>, String>,
    ) -> Option<Command> {
        match picked.map(<[PathBuf; 1]>::try_from) {
            Ok(Ok([file])) => return Some(Command::Import { id, kind, file }),
            Ok(Err(files)) if files.is_empty() => {
                "No file picked.".clone_into(&mut self.status.text);
            }
            Ok(Err(files)) => {
                self.status.error = Some(format!(
                    "The picker gave {} files. Pick one GPX file.",
                    files.len()
                ));
            }
            Err(error) => {
                self.status.error = Some(error);
                self.prompt(PromptKind::Import(id, kind), "");
            }
        }
        None
    }

    /// The session started the import of `file`. The bar shows it until the import ends.
    pub(crate) fn import_started(&mut self, file: &Path) {
        // A relative path has the parent "", which gives the picker an empty folder.
        if let Some(dir) = file.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            self.import_dir = Some(dir.to_path_buf());
        }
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
    /// the map of `id` draw again. The cursor stays on its adventure and on its line of the
    /// details, also when the cascade of a replaced track removed POIs above it.
    pub(crate) fn imported(&mut self, adventures: Vec<Adventure>, id: AdventureId, text: String) {
        self.reloaded(adventures);
        self.drop_shapes(id);
        self.map.reset();
        self.map.failed = None;
        self.importing = None;
        self.status.text = text;
    }
}
