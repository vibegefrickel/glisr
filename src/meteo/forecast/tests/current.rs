//! The current block: its values, the value of the current hour for a `null`, and the units.

use serde_json::json;

use super::*;
use crate::model::Current;

#[test]
fn the_current_block_has_the_gusts_the_clouds_and_the_freezing_level() {
    let forecast = &parse(LEIPZIG).unwrap()[0];
    let current = &forecast.current;
    assert_eq!(current.time.to_string(), "2026-11-19T22:45:00");
    assert_eq!(current.temperature, Some(10.5));
    assert_eq!(current.felt_temperature, Some(7.1));
    assert_eq!(current.humidity, Some(73));
    assert_eq!(current.weather_code, Some(3));
    assert_eq!(current.is_day, Some(false));
    assert_eq!(current.wind_speed, Some(16.4));
    assert_eq!(current.wind_direction, Some(237));
    assert_eq!(current.wind_gusts, Some(39.6));
    assert_eq!(current.cloud_cover, Some(100));
    assert_eq!(current.snow_depth, Some(0.0));
    assert_eq!(current.freezing_level, Some(1600.0));
    assert_eq!(current.precipitation, Some(0.0));
}

/// The fixture with a `null` in each listed field of `current`.
fn current_with_nulls(names: &[&str]) -> Current {
    let mut forecasts = changed(|value| {
        for name in names {
            value["current"][name] = Value::Null;
        }
    })
    .unwrap();
    assert_twelve_full_days(&forecasts[0]);
    forecasts.remove(0).current
}

#[test]
fn a_null_in_current_takes_the_value_of_the_current_hour() {
    let current = current_with_nulls(&[
        "temperature_2m",
        "weather_code",
        "is_day",
        "wind_speed_10m",
        "wind_direction_10m",
        "wind_gusts_10m",
        "precipitation",
    ]);
    assert_eq!(current.temperature, Some(10.5));
    assert_eq!(current.weather_code, Some(61));
    assert_eq!(current.is_day, Some(false));
    assert_eq!(current.wind_speed, Some(14.2));
    assert_eq!(current.wind_direction, Some(234));
    assert_eq!(current.wind_gusts, Some(33.8));
    assert_eq!(current.precipitation, Some(0.1));
    assert_eq!(current.humidity, Some(73), "the other values stay");
}

#[test]
fn a_null_without_an_hourly_column_is_no_value() {
    let current = current_with_nulls(&[
        "apparent_temperature",
        "relative_humidity_2m",
        "cloud_cover",
        "snow_depth",
        "freezing_level_height",
    ]);
    assert_eq!(current.felt_temperature, None);
    assert_eq!(current.humidity, None);
    assert_eq!(current.cloud_cover, None);
    assert_eq!(current.snow_depth, None);
    assert_eq!(current.freezing_level, None);
    assert_eq!(current.temperature, Some(10.5));
}

#[test]
fn a_null_in_current_and_in_its_hour_is_no_value() {
    let current = {
        let mut forecasts = changed(|value| {
            value["current"]["wind_speed_10m"] = Value::Null;
            value["current"]["weather_code"] = Value::Null;
            value["hourly"]["wind_speed_10m"][22] = Value::Null;
            value["hourly"]["weather_code"][22] = Value::Null;
        })
        .unwrap();
        forecasts.remove(0).current
    };
    assert_eq!(current.wind_speed, None);
    assert_eq!(current.weather_code, None);
    assert_eq!(current.wind_direction, Some(237));
}

#[test]
fn a_current_hour_outside_the_hourly_rows_gives_no_stand_in() {
    let forecasts = changed(|value| {
        value["current"]["time"] = json!("2027-01-01T00:15");
        value["current"]["temperature_2m"] = Value::Null;
    })
    .unwrap();
    assert_eq!(forecasts[0].current.temperature, None);
}

#[test]
fn the_snow_depth_turns_from_metres_into_centimetres() {
    let forecasts = changed(|value| value["current"]["snow_depth"] = json!(0.12)).unwrap();
    let depth = forecasts[0].current.snow_depth.unwrap();
    assert!((depth - 12.0).abs() < 1e-9);
}

#[test]
fn a_missing_or_null_new_current_value_is_no_value() {
    let forecasts = changed(|value| {
        value["hourly"]
            .as_object_mut()
            .unwrap()
            .remove("wind_gusts_10m");
        let current = value["current"].as_object_mut().unwrap();
        current.remove("wind_gusts_10m");
        current.remove("cloud_cover");
        current.insert("snow_depth".into(), Value::Null);
        current.insert("freezing_level_height".into(), Value::Null);
    })
    .unwrap();
    let current = &forecasts[0].current;
    assert_eq!(current.wind_gusts, None);
    assert_eq!(current.cloud_cover, None);
    assert_eq!(current.snow_depth, None);
    assert_eq!(current.freezing_level, None);
}

#[test]
fn is_day_one_is_the_day() {
    let forecasts = changed(|value| value["current"]["is_day"] = json!(1)).unwrap();
    assert_eq!(forecasts[0].current.is_day, Some(true));
}
