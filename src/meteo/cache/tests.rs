//! The round trip of a forecast through the cache file, the write without a temp file left, the
//! removal, the errors and the sweep of old temp files.

use super::*;
use crate::model::Place;

const LEIPZIG: &str = include_str!("../../meteo/fixtures/leipzig.json");

fn leipzig_place() -> Place {
    Place::at(51.34, 12.37)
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
    let mut fetched = crate::meteo::forecast::fetch(&client, server.base(), &places, 12, 0)
        .await
        .unwrap();
    fetched.forecasts.remove(0).1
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

#[test]
fn the_sweep_survives_a_forecast_folder_that_is_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    std::fs::create_dir_all(paths.forecast_dir().parent().unwrap()).unwrap();
    std::fs::write(paths.forecast_dir(), "no folder").unwrap();
    remove_stale_temps(&paths, Duration::ZERO);
    assert!(paths.forecast_dir().is_file());
}
