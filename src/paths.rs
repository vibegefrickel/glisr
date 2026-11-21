//! Where glisr reads and writes. The layout follows the XDG base directories, also on macOS,
//! so the files sit next to the dotfiles of the user: `~/.config/glisr`, `~/.local/share/glisr`,
//! `~/.cache/glisr` and `~/.local/state/glisr`. glisr also knows the old directories of wettr,
//! for the one-time move of the places, the forecasts and the config keys.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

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
    /// The `config.toml` and the `places.toml` of wettr, before the fold into glisr.
    pub(crate) wettr_config_dir: PathBuf,
    /// The forecast cache of wettr, before the fold into glisr.
    pub(crate) wettr_cache_dir: PathBuf,
}

impl Paths {
    /// Reads `HOME`, `GLISR_HOME` and the `XDG_*_HOME` variables of the process.
    pub(crate) fn from_env() -> anyhow::Result<Self> {
        Self::from_vars(|name| std::env::var_os(name))
    }

    /// `GLISR_HOME` puts all directories below one root, for tests and for a second profile.
    /// The directories of wettr then sit below `<root>/wettr`, so a second profile never moves
    /// the files of the real wettr.
    pub(crate) fn from_vars(lookup: impl Fn(&str) -> Option<OsString>) -> anyhow::Result<Self> {
        let dirs = AppDirs::from_vars("glisr", Some("GLISR_HOME"), &lookup)?;
        let wettr = match lookup("GLISR_HOME").filter(|root| !root.is_empty()) {
            Some(root) => AppDirs::below(&Path::new(&root).join("wettr"), dirs.home.clone()),
            None => AppDirs::from_vars("wettr", Some("WETTR_HOME"), &lookup)?,
        };
        Ok(Self::new(dirs, wettr))
    }

    /// The directories of glisr from `dirs`, the old directories of wettr from `wettr`.
    fn new(dirs: AppDirs, wettr: AppDirs) -> Self {
        Self {
            config_dir: dirs.config,
            data_dir: dirs.data,
            cache_dir: dirs.cache,
            state_dir: dirs.state,
            wettr_config_dir: wettr.config,
            wettr_cache_dir: wettr.cache,
        }
    }

    /// All directories below one root, for the tests of the app.
    #[cfg(test)]
    pub(crate) fn below(root: &Path) -> Self {
        Self::new(
            AppDirs::below(root, root.to_path_buf()),
            AppDirs::below(&root.join("wettr"), root.to_path_buf()),
        )
    }

    pub(crate) fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub(crate) fn database_file(&self) -> PathBuf {
        self.data_dir.join("glisr.sqlite3")
    }

    pub(crate) fn log_file(&self) -> PathBuf {
        self.state_dir.join("glisr.log")
    }

    /// One `<id>.json` file for each place.
    pub(crate) fn forecast_dir(&self) -> PathBuf {
        self.cache_dir.join("forecast")
    }

    /// The places of wettr, which glisr imports one time.
    pub(crate) fn wettr_places_file(&self) -> PathBuf {
        self.wettr_config_dir.join("places.toml")
    }

    /// The config of wettr, whose keys glisr takes over one time.
    pub(crate) fn wettr_config_file(&self) -> PathBuf {
        self.wettr_config_dir.join("config.toml")
    }

    /// The forecast cache of wettr, which glisr moves one time.
    pub(crate) fn wettr_forecast_dir(&self) -> PathBuf {
        self.wettr_cache_dir.join("forecast")
    }

    /// The output of `glisr paths`.
    #[expect(
        clippy::print_stdout,
        reason = "the command exists to print these lines"
    )]
    pub(crate) fn print(&self) {
        println!("config    {}", self.config_file().display());
        println!("database  {}", self.database_file().display());
        println!("forecast  {}", self.forecast_dir().display());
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
            paths.log_file(),
            PathBuf::from("/home/hiker/.local/state/glisr/glisr.log")
        );
        assert_eq!(
            paths.forecast_dir(),
            PathBuf::from("/home/hiker/.cache/glisr/forecast")
        );
        assert_eq!(
            paths.wettr_places_file(),
            PathBuf::from("/home/hiker/.config/wettr/places.toml")
        );
        assert_eq!(
            paths.wettr_forecast_dir(),
            PathBuf::from("/home/hiker/.cache/wettr/forecast")
        );
    }

    #[test]
    fn the_wettr_root_variable_moves_the_wettr_directories() {
        let paths = Paths::from_vars(lookup(&[
            ("HOME", "/home/hiker"),
            ("WETTR_HOME", "/tmp/wettr"),
        ]))
        .unwrap();
        assert_eq!(
            paths.wettr_config_file(),
            PathBuf::from("/tmp/wettr/config/config.toml")
        );
        assert!(paths.config_file().starts_with("/home/hiker/.config/glisr"));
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
        assert!(paths.log_file().starts_with("/tmp/profile"));
        assert!(paths.wettr_places_file().starts_with("/tmp/profile/wettr"));
        assert!(paths.wettr_forecast_dir().starts_with("/tmp/profile/wettr"));
    }

    #[test]
    fn below_puts_everything_under_one_root() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        assert!(paths.database_file().starts_with(dir.path()));
        paths.print();
    }
}
