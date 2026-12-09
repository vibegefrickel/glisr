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
    /// The offline copy of the OSM data of `glisr data update`.
    pub(crate) offline: OfflineConfig,
    /// The tickets of the traveller for the links of the Transport tab.
    pub(crate) transport: TransportConfig,
}

/// The table `[transport]` of `config.toml`: the tickets that the bahn.de link of `od` takes
/// into its price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TransportConfig {
    /// The BahnCard of the 2nd class: 0 (none), 25, 50 or 100.
    pub(crate) bahncard: u8,
    /// `true` when the traveller holds a Deutschlandticket. bahn.de then prices only the rides
    /// that it does not cover.
    pub(crate) deutschlandticket: bool,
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
    /// The file picker of `:import`: `auto` (yazi on `PATH`), `none` (the typed path), or a command
    /// with `{out}` for the chooser file and `{dir}` for the start folder.
    pub(crate) file_picker: String,
}

impl Default for RoutesConfig {
    fn default() -> Self {
        Self {
            brouter_profile: "hiking-mountain".to_owned(),
            file_picker: "auto".to_owned(),
        }
    }
}

/// The limits of `pois.corridor_m`. A wider corridor makes each query shorter, and at 5000 m a
/// track of 300 km needs more queries than `overpass::MOST_QUERIES`.
const CORRIDOR_M: std::ops::RangeInclusive<u32> = 100..=2000;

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
            corridor_m: 500,
        }
    }
}

/// The table `[offline]` of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct OfflineConfig {
    /// The Geofabrik paths below `https://download.geofabrik.de/europe/`, for example `germany`.
    pub(crate) regions: Vec<String>,
}

impl Default for OfflineConfig {
    fn default() -> Self {
        Self {
            regions: vec!["germany".to_owned(), "czech-republic".to_owned()],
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
            offline: OfflineConfig::default(),
            transport: TransportConfig::default(),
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
        let picker = &self.routes.file_picker;
        if !matches!(picker.as_str(), "auto" | "none") && !picker.contains("{out}") {
            bail!(
                "routes.file_picker must be \"auto\", \"none\" or a command with {{out}}, but it is \"{picker}\""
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
        let path = |region: &String| {
            !region.is_empty()
                && region.split('/').all(|part| {
                    !part.is_empty()
                        && part.chars().all(|character| {
                            character.is_ascii_lowercase()
                                || character.is_ascii_digit()
                                || character == '-'
                        })
                })
        };
        if let Some(region) = self.offline.regions.iter().find(|region| !path(region)) {
            bail!(
                "offline.regions must hold Geofabrik paths of lower-case letters, digits, `-` and `/`, but one is \"{region}\""
            );
        }
        if ![0, 25, 50, 100].contains(&self.transport.bahncard) {
            bail!(
                "transport.bahncard must be 0, 25, 50 or 100, but it is {}",
                self.transport.bahncard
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
mod tests;
