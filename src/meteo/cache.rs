//! The last forecast of each place, in `~/.cache/glisr/forecast/<id>.json`. The file holds the
//! fetch time (`Forecast::fetched_at`), so the TUI shows the cache at once and can mark it old.

use std::{path::PathBuf, time::Duration};

use anyhow::Context;
use tuilibr::files::{remove_stale_temps as sweep, write_atomic_unsynced};

use crate::{
    model::{Forecast, PlaceId},
    paths::Paths,
};

fn file(paths: &Paths, id: &PlaceId) -> PathBuf {
    paths.forecast_dir().join(format!("{}.json", id.as_str()))
}

/// Writes through a temp file and a rename, so a crash of the app never leaves a half file.
/// The write skips the `fsync`: the next fetch makes a file again that a crash of the system
/// cut short, and a fetch of many places then waits for no disk flush.
pub(crate) fn write(paths: &Paths, id: &PlaceId, forecast: &Forecast) -> anyhow::Result<()> {
    let target = file(paths, id);
    let text = serde_json::to_vec(forecast).context("serialize the forecast")?;
    write_atomic_unsynced(&target, &text, None)
        .with_context(|| format!("write {}", target.display()))
}

/// Deletes the cache file of a place that left the list. No file is fine.
pub(crate) fn remove(paths: &Paths, id: &PlaceId) -> anyhow::Result<()> {
    let path = file(paths, id);
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// No file is `None`. A file that does not parse is an error, and the caller fetches again.
pub(crate) fn read(paths: &Paths, id: &PlaceId) -> anyhow::Result<Option<Forecast>> {
    let path = file(paths, id);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .with_context(|| format!("parse {}", path.display()))
}

/// Removes the temp files that a killed write left in the forecast folder. A missing folder is
/// fine, and any other failure only goes to the log.
pub(crate) fn remove_stale_temps(paths: &Paths, max_age: Duration) {
    let dir = paths.forecast_dir();
    match sweep(&dir, max_age) {
        Ok(count) if count > 0 => {
            tracing::info!(count, dir = %dir.display(), "removed stale temp files");
        }
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!(%error, dir = %dir.display(), "sweep of temp files failed");
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Place;

    const LEIPZIG: &str = include_str!("../meteo/fixtures/leipzig.json");

    fn leipzig_place() -> Place {
        toml::from_str("latitude = 51.34\nlongitude = 12.37").unwrap()
    }

    /// The forecast of the fixture, through the same parse as the fetch.
    async fn forecast() -> Forecast {
        let server = crate::http::server::Server::start(vec![(
            "/v1/forecast",
            crate::http::server::Reply::ok(LEIPZIG),
        )])
        .await;
        let client = crate::http::http_client(Duration::from_secs(5)).unwrap();
        let places = [leipzig_place()];
        let mut forecasts = crate::meteo::forecast::fetch(&client, server.base(), &places, 12)
            .await
            .unwrap();
        forecasts.remove(0).1
    }

    #[tokio::test]
    async fn the_cache_round_trip_keeps_the_forecast() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        let forecast = forecast().await;
        write(&paths, &id, &forecast).unwrap();
        assert_eq!(read(&paths, &id).unwrap(), Some(forecast));
        assert!(paths.forecast_dir().join("51.3400_12.3700.json").is_file());
    }

    #[tokio::test]
    async fn a_cache_from_before_the_new_values_still_reads() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        let mut value = serde_json::to_value(forecast().await).unwrap();
        let current = value["current"].as_object_mut().unwrap();
        for key in ["wind_gusts", "cloud_cover", "snow_depth", "freezing_level"] {
            current.remove(key);
        }
        current.insert("pressure".to_owned(), serde_json::json!(988.3));
        let day = value["days"][0].as_object_mut().unwrap();
        for key in [
            "wind_gusts_max",
            "snowfall_sum",
            "uv_index_max",
            "sunshine_duration",
        ] {
            day.remove(key);
        }
        let hour = value["days"][0]["hours"][0].as_object_mut().unwrap();
        hour.remove("wind_gusts");
        hour.remove("snowfall");
        std::fs::create_dir_all(paths.forecast_dir()).unwrap();
        let file = paths.forecast_dir().join(format!("{id}.json"));
        std::fs::write(&file, value.to_string()).unwrap();
        let old = read(&paths, &id).unwrap().unwrap();
        assert_eq!(old.current.wind_gusts, None);
        assert_eq!(old.current.freezing_level, None);
        assert_eq!(old.days[0].uv_index_max, None);
        assert_eq!(old.days[0].hours[0].snowfall, None);
        assert_eq!(old.days[0].hours[1].snowfall, Some(0.0));
    }

    #[tokio::test]
    async fn the_cache_file_holds_the_fetch_time_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        let forecast = forecast().await;
        write(&paths, &id, &forecast).unwrap();
        let text = std::fs::read_to_string(file(&paths, &id)).unwrap();
        assert!(text.contains(&forecast.fetched_at.to_string()));
        let names: Vec<_> = std::fs::read_dir(paths.forecast_dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["51.3400_12.3700.json"]);
    }

    #[tokio::test]
    async fn a_second_write_replaces_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        let mut forecast = forecast().await;
        write(&paths, &id, &forecast).unwrap();
        forecast.elevation = 5.0;
        write(&paths, &id, &forecast).unwrap();
        assert!((read(&paths, &id).unwrap().unwrap().elevation - 5.0).abs() < 1e-9);
    }

    #[tokio::test]
    async fn remove_deletes_the_file_and_accepts_a_missing_one() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        remove(&paths, &id).unwrap();
        write(&paths, &id, &forecast().await).unwrap();
        remove(&paths, &id).unwrap();
        assert_eq!(read(&paths, &id).unwrap(), None);
    }

    #[test]
    fn remove_fails_on_a_directory_in_place_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        std::fs::create_dir_all(file(&paths, &id)).unwrap();
        let error = remove(&paths, &id).unwrap_err();
        assert!(format!("{error:#}").contains("51.3400_12.3700.json"));
    }

    #[test]
    fn a_missing_file_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        assert_eq!(read(&paths, &leipzig_place().id()).unwrap(), None);
    }

    #[test]
    fn a_broken_file_is_an_error_that_names_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        std::fs::create_dir_all(paths.forecast_dir()).unwrap();
        std::fs::write(file(&paths, &id), "{ not json").unwrap();
        let error = read(&paths, &id).unwrap_err();
        assert!(format!("{error:#}").contains("51.3400_12.3700.json"));
    }

    #[tokio::test]
    async fn a_directory_in_place_of_the_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let id = leipzig_place().id();
        std::fs::create_dir_all(file(&paths, &id)).unwrap();
        read(&paths, &id).unwrap_err();
        let forecast_dir = paths.forecast_dir();
        std::fs::remove_dir_all(&forecast_dir).unwrap();
        std::fs::write(&forecast_dir, "a file").unwrap();
        write(&paths, &id, &forecast().await).unwrap_err();
    }

    #[test]
    fn the_sweep_removes_old_temp_files_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        std::fs::create_dir_all(paths.forecast_dir()).unwrap();
        let temporary = paths.forecast_dir().join(".a.json.1.1.tmp");
        let kept = paths.forecast_dir().join("a.json");
        std::fs::write(&temporary, "").unwrap();
        std::fs::write(&kept, "").unwrap();
        remove_stale_temps(&paths, Duration::ZERO);
        assert!(!temporary.exists());
        assert!(kept.exists());
    }

    #[test]
    fn the_sweep_ignores_a_missing_directory() {
        let dir = tempfile::tempdir().unwrap();
        remove_stale_temps(&Paths::below(dir.path()), Duration::ZERO);
    }
}
