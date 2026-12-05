//! `:import` with the file picker: the loop lends the terminal to the picker of
//! `routes.file_picker`, and the app takes the picked files. The crate `tuilibr` runs the picker
//! (`programs::picker::pick`).

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

use ratatui::{Terminal, backend::Backend};
use tuilibr::{programs::picker, terminal::LendError};

use crate::tui::session::{Lend, routes::Session};

/// The error of a pick without a picker. The prompt of the path opens after it.
const NO_PICKER: &str = "No file picker is set. Type the path.";

/// The picker of `routes.file_picker` and the chooser file that it writes the picked paths to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FilePicker {
    pub(crate) command: Vec<String>,
    pub(crate) chooser: PathBuf,
}

impl FilePicker {
    /// The picker of the config value: `None` for `none`, and for `auto` without yazi on `path`.
    pub(crate) fn from_config(value: &str, path: Option<&OsStr>, chooser: PathBuf) -> Option<Self> {
        let command = match value {
            "none" => return None,
            "auto" => picker::yazi_command(path)?,
            command => picker::split_command(command),
        };
        Some(Self { command, chooser })
    }
}

/// Runs the picker in `dir` and gives the picked paths, or the status text of its error.
/// The cache folder exists only after the first forecast or map tile, so the run creates it:
/// a picker that cannot write the chooser file reads as "no file picked".
pub(super) fn pick_files(file_picker: &FilePicker, dir: &Path) -> Result<Vec<PathBuf>, String> {
    if let Some(folder) = file_picker.chooser.parent() {
        fs::create_dir_all(folder)
            .map_err(|error| format!("could not create {}: {error}", folder.display()))?;
    }
    picker::pick(&file_picker.command, &file_picker.chooser, dir).map_err(|error| error.to_string())
}

impl Session {
    /// Sets the picker of `:import`. Without a picker, `:import` opens the prompt of the path.
    pub(crate) fn use_file_picker(&mut self, picker: Option<FilePicker>) {
        self.app.file_picker = picker.is_some();
        self.file_picker = picker;
    }

    /// After `:import`: `lend` gives the terminal to the picker, and the app takes the picked
    /// files. The picker draws over the screen, so the caller sends the pictures again. When the
    /// picker ran, the result is `true`.
    pub(crate) fn run_file_picker<B: Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        lend: &mut impl Lend<B>,
    ) -> bool {
        let Some(pick) = self.app.file_pick.take() else {
            return false;
        };
        let Some(picker) = &self.file_picker else {
            let command = self
                .app
                .picked(pick.id, pick.kind, Err(NO_PICKER.to_owned()));
            self.run(command);
            return true;
        };
        let pick_files = self.pick_files;
        let picked = match lend.lend(terminal, || pick_files(picker, &pick.dir)) {
            Ok(picked) => picked,
            Err(LendError {
                error,
                value: Some(picked),
            }) => {
                tracing::warn!(%error, "take the terminal back after the file picker");
                picked
            }
            Err(error) => Err(error.to_string()),
        };
        let command = self.app.picked(pick.id, pick.kind, picked);
        self.run(command);
        true
    }
}

#[cfg(test)]
mod tests {
    //! The picker of the config and its run with small fake commands. No test starts yazi.

    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn the_config_gives_yazi_from_the_path_a_command_or_no_picker() {
        let dir = tempfile::tempdir().unwrap();
        let chooser = dir.path().join("chooser.txt");
        let yazi = dir.path().join("yazi");
        fs::write(&yazi, "").unwrap();
        fs::set_permissions(&yazi, fs::Permissions::from_mode(0o755)).unwrap();
        let path = Some(dir.path().as_os_str());
        let auto = FilePicker::from_config("auto", path, chooser.clone()).unwrap();
        assert_eq!(auto.command[0], yazi.to_string_lossy());
        assert_eq!(auto.chooser, chooser);
        let empty = tempfile::tempdir().unwrap();
        let no_yazi = Some(empty.path().as_os_str());
        assert_eq!(
            FilePicker::from_config("auto", no_yazi, chooser.clone()),
            None
        );
        assert_eq!(FilePicker::from_config("none", path, chooser.clone()), None);
        let command = FilePicker::from_config("lf -selection-path={out} {dir}", None, chooser);
        assert_eq!(
            command.unwrap().command,
            ["lf", "-selection-path={out}", "{dir}"]
        );
    }

    #[test]
    fn the_picker_gives_the_paths_of_the_chooser_file_or_the_text_of_its_error() {
        let dir = tempfile::tempdir().unwrap();
        let script = r#"printf '/tours/day.gpx\n' > "$0""#;
        let mut file_picker = FilePicker {
            command: ["sh", "-c", script, "{out}"].map(str::to_owned).to_vec(),
            chooser: dir.path().join("cache").join("chooser.txt"),
        };
        assert_eq!(
            pick_files(&file_picker, dir.path()),
            Ok(vec![PathBuf::from("/tours/day.gpx")])
        );
        assert!(!file_picker.chooser.exists());
        assert!(
            file_picker.chooser.parent().unwrap().is_dir(),
            "the run creates the folder"
        );
        file_picker.command = vec!["false".to_owned()];
        assert_eq!(
            pick_files(&file_picker, dir.path()),
            Err("false exited with exit status: 1".to_owned())
        );
        let file = dir.path().join("file");
        fs::write(&file, "").unwrap();
        file_picker.chooser = file.join("chooser.txt");
        let error = pick_files(&file_picker, dir.path()).unwrap_err();
        assert!(error.starts_with("could not create "), "{error}");
    }
}
