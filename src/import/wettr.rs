//! The one-time move of wettr into glisr. The migration that creates the table `places` reads
//! the places of `places.toml`. After it, the forecast cache moves to the cache folder of glisr,
//! and the keys `forecast_days` and `pictures` of the wettr config go into the glisr config. The
//! files of wettr stay, except the moved cache.

use std::{collections::HashSet, fmt::Write as _, path::Path};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use tuilibr::{
    dirs::{Moved, OtherVolume, move_once},
    files::write_atomic,
};

use crate::{model::Place, paths::Paths};

/// The keys of the wettr config that glisr takes over.
const CONFIG_KEYS: [&str; 2] = ["forecast_days", "pictures"];

/// The content of `places.toml`: one `[[place]]` table per place.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacesFile {
    #[serde(default, rename = "place")]
    places: Vec<Place>,
}

/// The places of wettr in the order of its file. No file means no places. A place with bad
/// coordinates or a second place with the same id is an error that names the place.
pub(crate) fn places(paths: &Paths) -> Result<Vec<Place>> {
    let path = paths.wettr_places_file();
    let Some(text) = read_optional(&path)? else {
        return Ok(Vec::new());
    };
    let file: PlacesFile =
        toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    let mut ids = HashSet::new();
    for (index, place) in file.places.iter().enumerate() {
        let number = index + 1;
        place
            .validate()
            .with_context(|| format!("place {number} in {}", path.display()))?;
        if !ids.insert(place.id()) {
            bail!(
                "place {number} in {} has the id {} of an earlier place",
                path.display(),
                place.id()
            );
        }
    }
    tracing::info!(
        count = file.places.len(),
        file = %path.display(),
        "imported the places of wettr"
    );
    Ok(file.places)
}

/// Moves the forecast cache and takes over the config keys. A failed step goes to the log only,
/// because the cache fills again and the config keys have defaults.
pub(crate) fn move_files(paths: &Paths) {
    let (old, new) = (paths.wettr_forecast_dir(), paths.forecast_dir());
    match move_once(&old, &new, OtherVolume::Leave) {
        Ok(Moved::NoOld | Moved::NewExists) => {}
        Ok(moved) => tracing::info!(?moved, old = %old.display(), "moved the forecast cache"),
        Err(error) => tracing::warn!(%error, old = %old.display(), "move the forecast cache"),
    }
    match merge_config(paths) {
        Ok(keys) if keys.is_empty() => {}
        Ok(keys) => tracing::info!(?keys, "took over the config keys of wettr"),
        Err(error) => tracing::warn!(error = format!("{error:#}"), "merge the wettr config"),
    }
}

/// Appends each key of `CONFIG_KEYS` that the wettr config has and the glisr config has not.
/// Returns the appended keys. The lines go to the end, so the comments of the file stay.
fn merge_config(paths: &Paths) -> Result<Vec<&'static str>> {
    let old_path = paths.wettr_config_file();
    let Some(old_text) = read_optional(&old_path)? else {
        return Ok(Vec::new());
    };
    let old: toml::Table =
        toml::from_str(&old_text).with_context(|| format!("parse {}", old_path.display()))?;
    let path = paths.config_file();
    let mut text = read_optional(&path)?.unwrap_or_default();
    let new: toml::Table =
        toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    let keys: Vec<&str> = CONFIG_KEYS
        .into_iter()
        .filter(|key| old.contains_key(*key) && !new.contains_key(*key))
        .collect();
    if keys.is_empty() {
        return Ok(keys);
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for key in &keys {
        writeln!(text, "{key} = {}", old[*key])?;
    }
    write_atomic(&path, text.as_bytes(), None)
        .with_context(|| format!("write {}", path.display()))?;
    Ok(keys)
}

/// The text of the file at `path`, or `None` when it does not exist.
fn read_optional(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("read {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const PLACES: &str = r#"
[[place]]
latitude = 51.33962
longitude = 12.37129
name = "Leipzig"
region = "Saxony"
country = "Germany"

[[place]]
latitude = 69.6496
longitude = 18.95508
name = "Tromsø"
favorite = true
"#;

    fn bench() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        std::fs::create_dir_all(&paths.wettr_config_dir).unwrap();
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        (dir, paths)
    }

    fn places_of(text: &str) -> Result<Vec<Place>> {
        let (_dir, paths) = bench();
        std::fs::write(paths.wettr_places_file(), text)?;
        places(&paths)
    }

    #[test]
    fn the_places_keep_the_order_the_region_and_the_star() {
        let places = places_of(PLACES).unwrap();
        assert_eq!(places.len(), 2);
        assert_eq!(places[0].name.as_deref(), Some("Leipzig, Saxony"));
        assert_eq!(places[0].country.as_deref(), Some("Germany"));
        assert!(!places[0].starred);
        assert!(places[1].starred);
    }

    #[test]
    fn no_file_means_no_places() {
        let (_dir, paths) = bench();
        assert!(places(&paths).unwrap().is_empty());
    }

    #[test]
    fn a_bad_place_names_its_number_and_the_file() {
        let error = places_of("[[place]]\nlatitude = 91.0\nlongitude = 0.0\n").unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("place 1 in"), "{text}");
        assert!(text.contains("latitude must be from -90 to 90"), "{text}");
        places_of("[[places]]\nlatitude = 1.0\nlongitude = 1.0\n").unwrap_err();
    }

    #[test]
    fn two_places_with_one_id_are_an_error() {
        let text = "[[place]]\nlatitude = 51.33962\nlongitude = 12.37129\n\n\
                    [[place]]\nlatitude = 51.339601\nlongitude = 12.371299\n";
        let error = places_of(text).unwrap_err();
        assert!(
            format!("{error:#}").contains("51.3396_12.3713"),
            "{error:#}"
        );
    }

    #[test]
    fn the_missing_config_keys_go_to_the_end_of_the_glisr_config() {
        let (_dir, paths) = bench();
        std::fs::write(
            paths.wettr_config_file(),
            "layout = \"minimal\"\nforecast_days = 7\npictures = false\n",
        )
        .unwrap();
        std::fs::write(paths.config_file(), "# mine\npictures = true").unwrap();
        assert_eq!(merge_config(&paths).unwrap(), ["forecast_days"]);
        let text = std::fs::read_to_string(paths.config_file()).unwrap();
        assert_eq!(text, "# mine\npictures = true\nforecast_days = 7\n");
        let config = Config::load(&paths).unwrap();
        assert_eq!(config.forecast_days, 7);
        assert!(config.pictures);
        assert!(merge_config(&paths).unwrap().is_empty());
    }

    #[test]
    fn without_a_glisr_config_the_keys_make_a_new_file() {
        let (_dir, paths) = bench();
        std::fs::write(paths.wettr_config_file(), "pictures = false\n").unwrap();
        assert_eq!(merge_config(&paths).unwrap(), ["pictures"]);
        assert!(!Config::load(&paths).unwrap().pictures);
    }

    #[test]
    fn without_a_wettr_config_nothing_changes() {
        let (_dir, paths) = bench();
        assert!(merge_config(&paths).unwrap().is_empty());
        assert!(!paths.config_file().exists());
    }

    #[test]
    fn a_broken_wettr_config_is_an_error_that_names_the_file() {
        let (_dir, paths) = bench();
        std::fs::write(paths.wettr_config_file(), "pictures = \n").unwrap();
        let error = merge_config(&paths).unwrap_err();
        assert!(format!("{error:#}").contains("config.toml"), "{error:#}");
        move_files(&paths);
    }

    #[test]
    fn the_forecast_cache_moves_once() {
        let (_dir, paths) = bench();
        std::fs::create_dir_all(paths.wettr_forecast_dir()).unwrap();
        std::fs::write(paths.wettr_forecast_dir().join("a.json"), "{}").unwrap();
        move_files(&paths);
        assert!(paths.forecast_dir().join("a.json").exists());
        assert!(!paths.wettr_forecast_dir().exists());
        move_files(&paths);
        assert!(paths.forecast_dir().join("a.json").exists());
    }
}
