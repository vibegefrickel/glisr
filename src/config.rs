//! `config.toml`: how glisr behaves. The file is optional. A missing file means the defaults.

use std::path::Path;

use anyhow::{Context, bail};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use tuilibr::frame::Layout;

use crate::{map::render::Look, model::PoiCategory, paths::Paths};

/// The range of `map.saturation` and `map.fade`.
const SHARE: std::ops::RangeInclusive<f64> = 0.0..=1.0;

/// The limit of Open-Meteo for the length of the forecast.
const FORECAST_DAYS: std::ops::RangeInclusive<i64> = 1..=16;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Config {
    /// How the TUI frames its two panes. `B` switches it for one run.
    #[serde(deserialize_with = "layout_from_text")]
    pub(crate) layout: Layout,
    /// Whether the TUI shows the Phosphor icons in a terminal with the Kitty graphics protocol.
    /// With `false`, the glyphs show. They also show in a terminal without Kitty support.
    pub(crate) pictures: bool,
    /// The length of the forecast of the Weather tab in days, from 1 to 16.
    pub(crate) forecast_days: i64,
    /// The tile map of the Routes tab.
    pub(crate) map: MapConfig,
    /// The planning links of the Routes tab.
    pub(crate) routes: RoutesConfig,
    /// The POIs along the tracks of the Routes tab.
    pub(crate) pois: PoisConfig,
}

/// The table `[map]` of `config.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct MapConfig {
    /// The cap of the tile cache in MiB. Above it, glisr erases the tiles with the oldest access
    /// time.
    pub(crate) cache_mib: u64,
    /// The share of the colour that the tiles keep, from 0.0 (grey) to 1.0 (all colours).
    pub(crate) saturation: f64,
    /// The blend of the tiles toward white, from 0.0 (no blend) to 1.0 (white).
    pub(crate) fade: f64,
}

impl Default for MapConfig {
    fn default() -> Self {
        let look = Look::default();
        Self {
            cache_mib: 500,
            saturation: look.saturation,
            fade: look.fade,
        }
    }
}

impl MapConfig {
    /// The cap of the tile cache in bytes.
    pub(crate) const fn cache_bytes(self) -> u64 {
        self.cache_mib.saturating_mul(1 << 20)
    }

    /// How the render softens the tiles.
    pub(crate) const fn look(self) -> Look {
        Look {
            saturation: self.saturation,
            fade: self.fade,
        }
    }

    /// An error names the key and the allowed range.
    fn validate(self) -> anyhow::Result<()> {
        if self.cache_mib == 0 {
            bail!("map.cache_mib must be 1 or more, but it is 0");
        }
        for (key, value) in [("saturation", self.saturation), ("fade", self.fade)] {
            if !SHARE.contains(&value) {
                bail!("map.{key} must be from 0.0 to 1.0, but it is {value}");
            }
        }
        Ok(())
    }
}

/// The table `[routes]` of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RoutesConfig {
    /// The profile of brouter-web that `ob` selects, for example `hiking-mountain` or
    /// `trekking`.
    pub(crate) brouter_profile: String,
}

impl Default for RoutesConfig {
    fn default() -> Self {
        Self {
            brouter_profile: "hiking-mountain".to_owned(),
        }
    }
}

/// The limits of `pois.corridor_m`.
const CORRIDOR_M: std::ops::RangeInclusive<u32> = 100..=5000;

/// The table `[pois]` of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PoisConfig {
    /// The categories that the fetch asks for. An empty list fetches no POIs.
    pub(crate) categories: Vec<PoiCategory>,
    /// The distance from the track in metres within which a POI counts.
    pub(crate) corridor_m: u32,
}

impl Default for PoisConfig {
    fn default() -> Self {
        Self {
            categories: PoiCategory::ALL.to_vec(),
            corridor_m: 1000,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            pictures: true,
            forecast_days: 12,
            map: MapConfig::default(),
            routes: RoutesConfig::default(),
            pois: PoisConfig::default(),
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
        let path = paths.config_file();
        let config: Self = read_toml(&path)?;
        config
            .validate()
            .with_context(|| format!("check {}", path.display()))?;
        Ok(config)
    }

    /// An error names the key and the allowed range.
    fn validate(&self) -> anyhow::Result<()> {
        self.map.validate()?;
        let profile = &self.routes.brouter_profile;
        let plain =
            |character: char| character.is_ascii_alphanumeric() || "-_.".contains(character);
        if profile.is_empty() || !profile.chars().all(plain) {
            bail!(
                "routes.brouter_profile must be a profile name of letters, digits, `-`, `_` and `.`, but it is \"{profile}\""
            );
        }
        if !CORRIDOR_M.contains(&self.pois.corridor_m) {
            bail!(
                "pois.corridor_m must be from {} to {}, but it is {}",
                CORRIDOR_M.start(),
                CORRIDOR_M.end(),
                self.pois.corridor_m
            );
        }
        if FORECAST_DAYS.contains(&self.forecast_days) {
            return Ok(());
        }
        bail!(
            "forecast_days must be from {} to {}, but it is {}",
            FORECAST_DAYS.start(),
            FORECAST_DAYS.end(),
            self.forecast_days
        )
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
    fn config_reads_the_forecast_days() {
        assert_eq!(load_config("").unwrap().forecast_days, 12);
        assert_eq!(
            load_config("forecast_days = 16\n").unwrap().forecast_days,
            16
        );
        load_config("forecast_days = 2.5\n").unwrap_err();
    }

    #[test]
    fn config_reads_the_cap_of_the_tile_cache() {
        let default = load_config("").unwrap().map;
        assert_eq!(default.cache_mib, 500);
        assert_eq!(default.cache_bytes(), 500 * 1024 * 1024);
        let map = load_config("[map]\ncache_mib = 20\n").unwrap().map;
        assert_eq!(map.cache_bytes(), 20 * 1024 * 1024);
        let error = load_config("[map]\ncache_mib = 0\n").unwrap_err();
        assert!(format!("{error:#}").contains("map.cache_mib"), "{error:#}");
        load_config("[map]\nzoom = 3\n").unwrap_err();
    }

    #[test]
    fn config_reads_the_look_of_the_tiles() {
        let default = load_config("").unwrap().map;
        assert_eq!(default.look(), Look::default());
        let map = load_config("[map]\nsaturation = 1\nfade = 0.0\n")
            .unwrap()
            .map;
        assert_eq!(
            map.look(),
            Look {
                saturation: 1.0,
                fade: 0.0
            }
        );
        for (key, value) in [
            ("saturation", "1.5"),
            ("saturation", "-0.1"),
            ("fade", "2"),
            ("fade", "nan"),
        ] {
            let error = load_config(&format!("[map]\n{key} = {value}\n")).unwrap_err();
            let text = format!("{error:#}");
            assert!(
                text.contains(&format!("map.{key} must be from 0.0 to 1.0")),
                "{text}"
            );
        }
        load_config("[map]\nfade = \"soft\"\n").unwrap_err();
    }

    #[test]
    fn config_reads_the_profile_of_brouter_web() {
        let default = load_config("").unwrap().routes;
        assert_eq!(default.brouter_profile, "hiking-mountain");
        let routes = load_config("[routes]\nbrouter_profile = \"trekking\"\n")
            .unwrap()
            .routes;
        assert_eq!(routes.brouter_profile, "trekking");
        for bad in ["", "hiking mountain", "a&b=c"] {
            let text = format!("[routes]\nbrouter_profile = \"{bad}\"\n");
            let error = load_config(&text).unwrap_err();
            assert!(
                format!("{error:#}").contains("routes.brouter_profile"),
                "{error:#}"
            );
        }
        load_config("[routes]\nprofile = \"trekking\"\n").unwrap_err();
    }

    #[test]
    fn a_bad_forecast_days_names_the_key_and_the_range() {
        for value in ["0", "17", "-1"] {
            let error = load_config(&format!("forecast_days = {value}\n")).unwrap_err();
            let text = format!("{error:#}");
            assert!(
                text.contains("forecast_days must be from 1 to 16"),
                "{text}"
            );
        }
    }

    #[test]
    fn config_reads_the_categories_and_the_corridor_of_the_pois() {
        let default = load_config("").unwrap().pois;
        assert_eq!(default.categories, PoiCategory::ALL);
        assert_eq!(default.corridor_m, 1000);
        let pois =
            load_config("[pois]\ncategories = [\"bakery\", \"shelter\"]\ncorridor_m = 500\n")
                .unwrap()
                .pois;
        assert_eq!(
            pois,
            PoisConfig {
                categories: vec![PoiCategory::Bakery, PoiCategory::Shelter],
                corridor_m: 500,
            }
        );
        for bad in ["50", "5001"] {
            let error = load_config(&format!("[pois]\ncorridor_m = {bad}\n")).unwrap_err();
            assert!(
                format!("{error:#}").contains("pois.corridor_m must be from 100 to 5000"),
                "{error:#}"
            );
        }
        load_config("[pois]\ncategories = [\"pub\"]\n").unwrap_err();
    }

    #[test]
    fn a_config_path_that_is_a_directory_is_an_error() {
        let (_dir, paths) = paths_with(None);
        std::fs::create_dir_all(paths.config_file()).unwrap();
        let error = Config::load(&paths).unwrap_err();
        assert!(format!("{error:#}").contains("read"), "{error:#}");
    }
}
