//! `config.toml`: how glisr behaves. The file is optional. A missing file means the defaults.

use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use tuilibr::frame::Layout;

use crate::paths::Paths;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Config {
    /// How the TUI frames its two panes. `B` switches it for one run.
    #[serde(deserialize_with = "layout_from_text")]
    pub(crate) layout: Layout,
    /// Whether the TUI shows the Phosphor icons in a terminal with the Kitty graphics protocol.
    /// With `false`, the glyphs show. They also show in a terminal without Kitty support.
    pub(crate) pictures: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            pictures: true,
        }
    }
}

/// Reads the layout through `FromStr`, so an unknown value stays an error.
fn layout_from_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Layout, D::Error> {
    String::deserialize(deserializer)?
        .parse()
        .map_err(|error| serde::de::Error::custom(format!("layout: {error}")))
}

impl Config {
    /// If `config.toml` does not exist, glisr uses the defaults. A file with an error stops the
    /// start, because a silent fallback hides a typo.
    pub(crate) fn load(paths: &Paths) -> anyhow::Result<Self> {
        read_toml(&paths.config_file())
    }
}

/// If the file does not exist, the result is the default value.
fn read_toml<T: DeserializeOwned + Default>(path: &Path) -> anyhow::Result<T> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    toml::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths_with(config: Option<&str>) -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        if let Some(text) = config {
            std::fs::write(paths.config_file(), text).unwrap();
        }
        (dir, paths)
    }

    fn load_config(text: &str) -> anyhow::Result<Config> {
        let (_dir, paths) = paths_with(Some(text));
        Config::load(&paths)
    }

    #[test]
    fn missing_config_is_default() {
        let (_dir, paths) = paths_with(None);
        let config = Config::load(&paths).unwrap();
        assert_eq!(config.layout, Layout::Maximal);
        assert!(config.pictures);
    }

    #[test]
    fn an_empty_config_is_default() {
        let config = load_config("").unwrap();
        assert_eq!(config.layout, Layout::Maximal);
        assert!(config.pictures);
    }

    #[test]
    fn config_reads_the_pictures_switch() {
        assert!(!load_config("pictures = false\n").unwrap().pictures);
        assert!(load_config("pictures = true\n").unwrap().pictures);
    }

    #[test]
    fn config_reads_the_layout() {
        assert_eq!(
            load_config("layout = \"minimal\"\n").unwrap().layout,
            Layout::Minimal
        );
        assert_eq!(
            load_config("layout = \"Maximal\"\n").unwrap().layout,
            Layout::Maximal
        );
    }

    #[test]
    fn unknown_key_is_an_error() {
        let error = load_config("unit = \"oz\"\n").unwrap_err();
        assert!(format!("{error:#}").contains("unit"), "{error:#}");
    }

    #[test]
    fn a_bad_layout_names_the_key_and_the_allowed_values() {
        let error = load_config("layout = \"wide\"\n").unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("layout:"), "{text}");
        assert!(text.contains("wide"), "{text}");
        assert!(text.contains("\"minimal\" or \"maximal\""), "{text}");
    }

    #[test]
    fn a_layout_that_is_not_a_text_is_an_error() {
        load_config("layout = 3\n").unwrap_err();
    }

    #[test]
    fn a_config_path_that_is_a_directory_is_an_error() {
        let (_dir, paths) = paths_with(None);
        std::fs::create_dir_all(paths.config_file()).unwrap();
        let error = Config::load(&paths).unwrap_err();
        assert!(format!("{error:#}").contains("read"), "{error:#}");
    }
}
