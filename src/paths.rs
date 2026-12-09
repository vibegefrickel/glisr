//! Where glisr reads and writes. The layout follows the XDG base directories, also on macOS,
//! so the files sit next to the dotfiles of the user: `~/.config/glisr`, `~/.local/share/glisr`,
//! `~/.cache/glisr` and `~/.local/state/glisr`.

use std::{ffi::OsString, path::PathBuf};

use tuilibr::dirs::AppDirs;

#[derive(Debug, Clone)]
#[expect(
    clippy::struct_field_names,
    reason = "the directories are named after their XDG kind"
)]
pub(crate) struct Paths {
    /// `config.toml`.
    pub(crate) config_dir: PathBuf,
    /// The SQLite file with the closet and the lists. It is the only copy of the data.
    pub(crate) data_dir: PathBuf,
    /// The last forecast of each place. Everything here is a copy of public data.
    pub(crate) cache_dir: PathBuf,
    /// The log file.
    pub(crate) state_dir: PathBuf,
}

impl Paths {
    /// Reads `HOME`, `GLISR_HOME` and the `XDG_*_HOME` variables of the process.
    pub(crate) fn from_env() -> anyhow::Result<Self> {
        Self::from_vars(|name| std::env::var_os(name))
    }

    /// `GLISR_HOME` puts all directories below one root, for tests and for a second profile.
    pub(crate) fn from_vars(lookup: impl Fn(&str) -> Option<OsString>) -> anyhow::Result<Self> {
        Ok(Self::new(AppDirs::from_vars(
            "glisr",
            Some("GLISR_HOME"),
            &lookup,
        )?))
    }

    /// The directories of glisr from `dirs`.
    fn new(dirs: AppDirs) -> Self {
        Self {
            config_dir: dirs.config,
            data_dir: dirs.data,
            cache_dir: dirs.cache,
            state_dir: dirs.state,
        }
    }

    /// All directories below one root, for the tests of the app.
    #[cfg(test)]
    pub(crate) fn below(root: &std::path::Path) -> Self {
        Self::new(AppDirs::below(root, root.to_path_buf()))
    }

    pub(crate) fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub(crate) fn database_file(&self) -> PathBuf {
        self.data_dir.join("glisr.sqlite3")
    }

    /// The offline copy of the OSM data, the downloads of `glisr data update` below it. Only the
    /// module `offline` reads and writes here, and `glisr backup` does not copy it.
    pub(crate) fn offline_dir(&self) -> PathBuf {
        self.data_dir.join("offline")
    }

    pub(crate) fn log_file(&self) -> PathBuf {
        self.state_dir.join("glisr.log")
    }

    /// One `<id>.json` file for each place.
    pub(crate) fn forecast_dir(&self) -> PathBuf {
        self.cache_dir.join("forecast")
    }

    /// The map tiles, `<layer>/<z>/<x>/<y>.png`.
    pub(crate) fn tiles_dir(&self) -> PathBuf {
        self.cache_dir.join("tiles")
    }

    /// The A4 sheets as PDF: `<id>-<name>.pdf` of an adventure, `list-<id>-<name>.pdf` of a
    /// packing list, `weather-<place id>-<name>.pdf` of a forecast, and `transport-<id>-<name>.pdf`
    /// or `trips-<name>.pdf` of the Transport tab.
    pub(crate) fn sheets_dir(&self) -> PathBuf {
        self.cache_dir.join("sheets")
    }

    /// The file where the file picker of `:import` writes the picked paths, one per process.
    pub(crate) fn chooser_file(&self) -> PathBuf {
        self.cache_dir
            .join(format!("chooser-{}.txt", std::process::id()))
    }

    /// The output of `glisr paths`.
    #[expect(
        clippy::print_stdout,
        reason = "the command exists to print these lines"
    )]
    pub(crate) fn print(&self) {
        println!("config    {}", self.config_file().display());
        println!("database  {}", self.database_file().display());
        println!("offline   {}", self.offline_dir().display());
        println!("forecast  {}", self.forecast_dir().display());
        println!("tiles     {}", self.tiles_dir().display());
        println!("log       {}", self.log_file().display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn the_files_sit_below_the_xdg_directories() {
        let paths = Paths::from_vars(lookup(&[("HOME", "/home/hiker")])).unwrap();
        assert_eq!(
            paths.config_file(),
            PathBuf::from("/home/hiker/.config/glisr/config.toml")
        );
        assert_eq!(
            paths.database_file(),
            PathBuf::from("/home/hiker/.local/share/glisr/glisr.sqlite3")
        );
        assert_eq!(
            paths.offline_dir(),
            PathBuf::from("/home/hiker/.local/share/glisr/offline")
        );
        assert_eq!(
            paths.log_file(),
            PathBuf::from("/home/hiker/.local/state/glisr/glisr.log")
        );
        assert_eq!(
            paths.forecast_dir(),
            PathBuf::from("/home/hiker/.cache/glisr/forecast")
        );
        assert_eq!(
            paths.tiles_dir(),
            PathBuf::from("/home/hiker/.cache/glisr/tiles")
        );
    }

    #[test]
    fn the_root_variable_moves_every_directory() {
        let paths = Paths::from_vars(lookup(&[
            ("HOME", "/home/hiker"),
            ("GLISR_HOME", "/tmp/profile"),
        ]))
        .unwrap();
        assert!(paths.config_file().starts_with("/tmp/profile"));
        assert!(paths.database_file().starts_with("/tmp/profile"));
        assert!(paths.offline_dir().starts_with("/tmp/profile"));
        assert!(paths.log_file().starts_with("/tmp/profile"));
    }

    #[test]
    fn below_puts_everything_under_one_root() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        assert!(paths.database_file().starts_with(dir.path()));
        paths.print();
    }
}
